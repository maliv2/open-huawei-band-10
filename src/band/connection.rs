use super::*;
use std::sync::OnceLock;
use tokio::sync::{mpsc, oneshot};

pub(super) async fn initialize(channel: &mut Channel, key: &[u8]) {
    let commands = supported_commands(channel, key, 1, &[0x31, 0x35, 0x37]).await;
    if commands.contains(&0x31) {
        let _ =
            exchange_decrypted(channel, key, 1, 0x31, &[1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0]).await;
    }
    if commands.contains(&0x37)
        && let Ok(ext) = exchange_decrypted(channel, key, 1, 0x37, &[1, 0]).await
        && extended_capability(&ext, 109)
    {
        // Read wear status on multi-device firmware. The tested Band 10 does
        // not acknowledge the separate 0x3e device relationship command.
        let _ = exchange_decrypted(channel, key, 1, 0x3d, &[1, 0]).await;
    }
    if commands.contains(&0x35) {
        let _ = exchange_decrypted(channel, key, 1, 0x35, &[1, 1, 1]).await;
    }
}

pub(super) struct Link {
    pub device: bluer::Device,
    pub owned: bool,
    pub initialized: bool,
    pub channel: Channel,
    pub key: Zeroizing<Vec<u8>>,
    pub firmware: Option<String>,
}

impl Link {
    pub async fn alive(&self) -> bool {
        matches!(
            timeout(Duration::from_secs(2), self.device.is_connected()).await,
            Ok(Ok(true))
        )
    }
    pub async fn execute(&mut self, task: SessionTask) -> Result<Status> {
        // Stop an alert before optional capability queries on a fresh link.
        if !self.initialized && !matches!(task, SessionTask::StopAlert) {
            initialize(&mut self.channel, &self.key).await;
            self.initialized = true;
        }
        let (battery, detail, activity) = execute_task(&mut self.channel, &self.key, task).await?;
        Ok(Status {
            battery,
            firmware: self.firmware.clone(),
            activity,
            huawei_message: Some(tr_format!(
                "HiChain session authenticated. {}",
                "HiChain oturumu doğrulandı. {}",
                detail.unwrap_or_default()
            )),
        })
    }
}

pub(super) async fn close(link: &mut Option<Link>) {
    CONNECTED.store(false, Ordering::Relaxed);
    if let Some(active) = link.take()
        && active.owned
    {
        let _ = timeout(Duration::from_secs(2), active.device.disconnect()).await;
    }
}

pub(super) struct Request {
    band: Band,
    pair: bool,
    task: SessionTask,
    reply: oneshot::Sender<Result<Status>>,
}

type Sender = mpsc::UnboundedSender<Option<Request>>;
pub(super) static WORKER: OnceLock<Sender> = OnceLock::new();
static CONNECTED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN: tokio::sync::Notify = tokio::sync::Notify::const_new();
static STOPPED: AtomicBool = AtomicBool::new(false);
pub fn connected() -> bool {
    CONNECTED.load(Ordering::Relaxed)
}

pub fn start_worker() {
    WORKER.get_or_init(|| {
        let (sender, receiver) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                runtime.block_on(serve(receiver));
            }
            STOPPED.store(true, Ordering::Release);
        });
        sender
    });
}

pub fn stop_worker() {
    if let Some(sender) = WORKER.get() {
        SHUTDOWN.notify_one();
        let _ = sender.send(None);
        for _ in 0..50 {
            if STOPPED.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

pub(super) async fn submit(
    sender: &Sender,
    band: Band,
    pair: bool,
    task: SessionTask,
) -> Result<Status> {
    let (reply, rx) = oneshot::channel();
    sender
        .send(Some(Request {
            band,
            pair,
            task,
            reply,
        }))
        .map_err(|_| {
            anyhow::anyhow!(tr!(
                "Bluetooth worker unavailable.",
                "Bluetooth işçisi kapalı."
            ))
        })?;
    rx.await.context(tr!(
        "Bluetooth operation interrupted.",
        "Bluetooth işlemi yarıda kesildi."
    ))?
}

// A lost response must never cause a second start. Keep outstanding stops
// scoped to the original band across requests, even when BlueZ is powered off.
#[derive(Default)]
struct PendingStops(std::collections::BTreeSet<bluer::Address>);

impl PendingStops {
    fn needs_stop(&self, address: bluer::Address) -> bool {
        self.0.contains(&address)
    }

    async fn retry<T>(
        &mut self,
        address: bluer::Address,
        mut send: impl AsyncFnMut(SessionTask) -> Result<T>,
    ) -> Result<T> {
        self.0.insert(address);
        let mut last = None;
        for delay in [0, 750, 2000] {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            match send(SessionTask::StopAlert).await {
                Ok(status) => {
                    self.0.remove(&address);
                    return Ok(status);
                }
                Err(error) => last = Some(error),
            }
        }
        Err(last.expect("at least one stop attempt")).context(tr!(
            "Could not confirm the alert stopped. Stop it on the band. The app will retry on reconnect.",
            "Uyarının durduğu doğrulanamadı. Bileklikten kapat. Bağlanınca tekrar denenecek."
        ))
    }
}

async fn recover_stop(
    band: &Band,
    link: &mut Option<Link>,
    pending: &mut PendingStops,
) -> Result<Status> {
    pending
        .retry(band.address, async |task| {
            let attempt = timeout(
                Duration::from_secs(15),
                run_request(band, false, task, link),
            )
            .await;
            match attempt {
                Ok(Ok(status)) => Ok(status),
                failed => {
                    close(link).await;
                    failed?
                }
            }
        })
        .await
}

pub(super) async fn standalone(band: &Band, pair: bool, task: SessionTask) -> Result<Status> {
    let mut link = None;
    let result = dispatch(band, pair, task, &mut link, &mut PendingStops::default()).await;
    close(&mut link).await;
    result
}

async fn dispatch(
    band: &Band,
    pair: bool,
    task: SessionTask,
    link: &mut Option<Link>,
    pending: &mut PendingStops,
) -> Result<Status> {
    if matches!(task, SessionTask::StopAlert) {
        return recover_stop(band, link, pending).await;
    }
    if pending.needs_stop(band.address) {
        let recovery = recover_stop(band, link, pending).await;
        // Never start another alert while a stop is unconfirmed. A firmware
        // rejection must not permanently block other features such as sync.
        if matches!(task, SessionTask::FindDevice { .. }) {
            recovery?;
        }
    }
    let alert = match &task {
        SessionTask::FindDevice { pending, .. } => Some(pending.clone()),
        _ => None,
    };
    let result = run_request(band, pair, task, link).await;
    if alert.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return recover_stop(band, link, pending).await;
    }
    result
}

async fn serve(mut receiver: mpsc::UnboundedReceiver<Option<Request>>) {
    let mut pending = PendingStops::default();
    let mut link: Option<Link> = None;
    loop {
        let request = if let Some(active) = link.as_mut() {
            tokio::select! {
                request = receiver.recv() => request,
                frame = active.channel.stream.next() => {
                    if let Some(frame)=frame {
                        let _ = active.channel.handle_event(&frame).await;
                    } else {close(&mut link).await;}
                    continue;
                }
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    if !active.alive().await { close(&mut link).await; }
                    continue;
                }
            }
        } else {
            receiver.recv().await
        };
        let Some(Some(request)) = request else { break };
        let finding = matches!(
            request.task,
            SessionTask::FindDevice { .. } | SessionTask::StopAlert
        ) || pending.needs_stop(request.band.address);
        let result = tokio::select! {
            result = dispatch(&request.band, request.pair, request.task, &mut link, &mut pending) => result,
            _ = SHUTDOWN.notified() => {
                if finding && let Some(active) = link.as_mut() && active.device.address() == request.band.address {
                    let _ = timeout(Duration::from_millis(1500), stop_alert(&mut active.channel, &active.key)).await;
                }
                break;
            },
        };
        // A rejected setting or music command need not tear down a working BLE session.
        if let Err(error) = &result
            && let Some(active) = &link
            && (error.is::<bluer::Error>()
                || error.is::<tokio::time::error::Elapsed>()
                || is_session_rejected(error)
                || !active.alive().await)
        {
            close(&mut link).await;
        }
        CONNECTED.store(link.is_some(), Ordering::Relaxed);
        let _ = request.reply.send(result);
    }
    close(&mut link).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test(start_paused = true)]
    async fn lost_stop_retries_only_stop_and_clears_on_ack() -> Result<()> {
        let mut pending = PendingStops::default();
        let band = bluer::Address([1; 6]);
        let mut attempts = 0;
        pending
            .retry(band, async |task| {
                assert!(matches!(task, SessionTask::StopAlert));
                attempts += 1;
                ensure!(attempts == 3, "offline");
                Ok(())
            })
            .await?;
        assert_eq!(attempts, 3);
        assert!(!pending.needs_stop(band));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn failed_stops_remain_pending_only_for_the_original_band() -> Result<()> {
        let mut pending = PendingStops::default();
        let first = bluer::Address([1; 6]);
        let second = bluer::Address([2; 6]);
        let mut attempts = 0;
        let failed: Result<()> = pending
            .retry(first, async |_| {
                attempts += 1;
                anyhow::bail!("offline")
            })
            .await;
        assert!(failed.is_err());
        assert_eq!(attempts, 3);
        assert!(!pending.needs_stop(second));
        pending.retry(second, async |_| Ok(())).await?;
        assert!(pending.needs_stop(first));
        pending.retry(first, async |_| Ok(())).await?;
        assert!(!pending.needs_stop(first));
        Ok(())
    }

    #[test]
    #[ignore = "keeps an authenticated connection open across two reads"]
    fn paired_band_persistent_connection() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut devices = discover().await?.into_iter().filter(|b| b.paired);
                let band = devices.next().context("Bileklik bulunamadı.")?;
                ensure!(devices.next().is_none(), "Tek bileklik gerekli.");
                let mut link = None;
                let response = async {
                    run_request(&band, false, SessionTask::Battery, &mut link).await?;
                    let active = link.as_mut().context("HiChain oturumu kurulamadı.")?;
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    ensure!(active.alive().await, "Bağlantı kesildi.");
                    ensure!(
                        active
                            .execute(SessionTask::Battery)
                            .await?
                            .battery
                            .is_some(),
                        "İkinci pil sorgusu yanıtlanmadı."
                    );
                    Ok(())
                }
                .await;
                close(&mut link).await;
                response
            })
    }
}
