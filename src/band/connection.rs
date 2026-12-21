use super::*;
use std::sync::OnceLock;
use tokio::sync::{mpsc, oneshot};

#[derive(Clone, Copy)]
struct FirstSetup {
    accept_agreements: bool,
    locale: Option<&'static str>,
}

fn product_info_tags() -> Vec<u8> {
    let mut tags = Vec::new();
    for tag in [1, 2, 7, 10, 17, 18, 22, 26, 29, 30, 31, 32, 33, 34, 35] {
        hichain::tlv(&mut tags, tag, &[]);
    }
    tags
}

fn service_list_payload() -> Vec<u8> {
    let mut services = Vec::new();
    hichain::tlv(
        &mut services,
        1,
        &[
            2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
            26, 27, 29, 32, 34, 35, 36, 37, 38, 39, 42, 43, 45, 46, 48, 50, 51, 52, 53,
        ],
    );
    services
}

fn accept_agreement_payload(timestamp_ms: i64) -> Vec<u8> {
    let ts = timestamp_ms.to_string();
    let mut list = Vec::new();
    for name in [
        "software_update_service_statement",
        "device_information_management",
        "user_license_agreement",
    ] {
        let mut entry = Vec::new();
        hichain::tlv(&mut entry, 0x03, name.as_bytes());
        hichain::tlv(&mut entry, 0x04, &[0x01]);
        hichain::tlv(&mut entry, 0x05, b"20230508-20230508-0-0");
        hichain::tlv(&mut entry, 0x06, ts.as_bytes());
        hichain::tlv(&mut list, 0x82, &entry);
    }
    let mut root = Vec::new();
    hichain::tlv(&mut root, 0x81, &list);
    root
}

fn confirm_agreement(reply: &[u8]) -> Result<()> {
    let fields = fitness::fields(reply)?;
    ensure!(
        find_tlv(&fields, 0x7f).and_then(be_uint) == Some(100_000),
        tr!(
            "The band did not confirm the device setup statements.",
            "Bileklik cihaz kurulum beyanlarını onaylamadı."
        )
    );
    Ok(())
}

fn reverse_capabilities_payload() -> Vec<u8> {
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x01, &[0xFD, 0xF7, 0x33, 0xFA, 0x29, 0x37]);
    payload
}

fn setup_device_status_payload(device_name: &str) -> Vec<u8> {
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x01, &[0x01]);
    hichain::tlv(&mut payload, 0x02, device_name.as_bytes());
    hichain::tlv(&mut payload, 0x03, &[0x00]);
    payload
}

fn offline_payload(ext: &[u8]) -> Vec<u8> {
    let mut req = vec![1, 1, 0];
    if extended_capability(ext, 172) {
        req.extend_from_slice(&[3, 1, 1]);
    }
    req
}

fn confirm_offline(reply: &[u8]) -> Result<()> {
    let fields = fitness::fields(reply)?;
    ensure!(
        find_tlv(&fields, 2).and_then(be_uint) == Some(0)
            && find_tlv(&fields, 0x7f).is_none_or(|value| be_uint(value) == Some(100000)),
        tr!(
            "The band did not confirm account-free setup. No account switch was requested.",
            "Bileklik hesapsız kurulumu onaylamadı. Hesap değişikliği istenmedi."
        )
    );
    Ok(())
}

async fn initialize(
    channel: &mut Channel,
    key: &[u8],
    device_name: &str,
    offline: bool,
    setup: Option<FirstSetup>,
) -> Result<()> {
    if setup.is_some() {
        let _ = exchange_decrypted(channel, key, 1, 7, &product_info_tags()).await?;
        set_time_on_channel(channel, key).await?;
        let _ = read_authenticated_battery(channel, key).await?;
        let _ = exchange_decrypted(channel, key, 1, 2, &service_list_payload()).await?;
    }
    let commands = supported_commands(channel, key, 1, &[0x31, 0x35, 0x37]).await;
    let ext = if commands.contains(&0x37) {
        exchange_decrypted(channel, key, 1, 0x37, &[1, 0])
            .await
            .ok()
    } else {
        None
    };
    if let Some(ext) = ext.as_deref()
        && offline
        && supported_commands(channel, key, 0x1a, &[5, 6]).await == [5, 6]
    {
        // Never send 1a/06: that confirms an account switch on some firmware.
        let reply = exchange_decrypted(channel, key, 0x1a, 5, &offline_payload(ext)).await?;
        confirm_offline(&reply)?;
    }
    if commands.contains(&0x31) {
        let _ =
            exchange_decrypted(channel, key, 1, 0x31, &[1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0]).await;
    }
    if setup.is_some_and(|s| s.accept_agreements)
        && supported_commands(channel, key, 1, &[0x30]).await == [0x30]
    {
        let payload = accept_agreement_payload(chrono::Utc::now().timestamp_millis());
        let reply = exchange_decrypted(channel, key, 1, 0x30, &payload).await?;
        confirm_agreement(&reply)?;
    }
    if let Some(ext) = ext {
        if extended_capability(&ext, 182) {
            let payload = reverse_capabilities_payload();
            let _ = exchange_decrypted(channel, key, 1, 0x3f, &payload).await;
        }
        if extended_capability(&ext, 109) {
            // The band does not send a response to 0x01/0x3e (SetUpDeviceStatus);
            // send it fire-and-forget with a short pause before reading wear status.
            if let Ok(packet) =
                encrypted_packet(key, 1, 0x3e, &setup_device_status_payload(device_name))
            {
                let _ = channel.send(packet).await;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let _ = exchange_decrypted(channel, key, 1, 0x3d, &[1, 0]).await;
        }
    }
    if commands.contains(&0x35) {
        let _ = exchange_decrypted(channel, key, 1, 0x35, &[1, 1, 1]).await;
    }
    setup_gps_on_channel(channel, key).await;
    if let Some(locale) = setup.and_then(|s| s.locale)
        && supported_commands(channel, key, 0x0c, &[1]).await == [1]
    {
        let _ = exchange_decrypted(channel, key, 0x0c, 1, &language_payload(locale, false)).await;
    }
    Ok(())
}

pub(super) struct Link {
    pub device: bluer::Device,
    pub device_name: String,
    pub owned: bool,
    pub initialized: bool,
    pub offline: bool,
    pub check_at: Option<Instant>,
    pub expired: bool,
    pub channel: Channel,
    pub key: Zeroizing<Vec<u8>>,
    pub firmware: Option<String>,
}

impl Link {
    // Battery reads can succeed in cleartext after HiChain expires.
    async fn probe_session(&mut self) -> Result<()> {
        let reply = exchange_decrypted(
            &mut self.channel,
            &self.key,
            1,
            0x03,
            &[0x81, 0x05, 0x02, 0x01, 0x01, 0x03, 0x01, 0x08],
        )
        .await?;
        ensure!(
            find_tlv(&fitness::fields(&reply)?, 0x81).is_some(),
            tr!("Missing capability reply.", "Yetenek yanıtı eksik.")
        );
        Ok(())
    }

    pub(super) async fn session_rejected(&mut self, wait: Duration) -> bool {
        matches!(timeout(wait, self.probe_session()).await,
            Ok(Err(err)) if is_session_rejected(&err))
    }

    pub async fn alive(&self) -> bool {
        matches!(
            timeout(Duration::from_secs(2), self.device.is_connected()).await,
            Ok(Ok(true))
        )
    }
    pub async fn execute(&mut self, task: SessionTask) -> Result<Status> {
        let setup = match task {
            SessionTask::PairAfterReset {
                accept_agreements,
                locale,
            } => Some(FirstSetup {
                accept_agreements,
                locale,
            }),
            _ => None,
        };
        // Stop an alert before optional capability queries on a fresh link.
        if !self.initialized && !matches!(task, SessionTask::StopAlert) {
            initialize(
                &mut self.channel,
                &self.key,
                &self.device_name,
                self.offline,
                setup,
            )
            .await?;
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
    EXPIRED.store(false, Ordering::Relaxed);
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
static EXPIRED: AtomicBool = AtomicBool::new(false);
pub fn session_expired() -> bool {
    EXPIRED.load(Ordering::Relaxed)
}
static CONNECTED: AtomicBool = AtomicBool::new(false);
static RELEASE_TO_PHONE: tokio::sync::Notify = tokio::sync::Notify::const_new();

pub fn release_to_phone() {
    RELEASE_TO_PHONE.notify_one();
}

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
    let mut last_music: Option<MusicInfo> = None;
    loop {
        let request = if let Some(active) = link.as_mut() {
            let check_at = active.check_at;
            let music_open = MUSIC_SCREEN_OPEN.load(Ordering::Relaxed);
            tokio::select! {
                _ = RELEASE_TO_PHONE.notified() => {
                    // Release only our own idle connection. Never unpair or drop a pending stop.
                    if crate::companion::ACTIVE.load(Ordering::Acquire)
                        && !pending.needs_stop(active.device.address()) {
                        close(&mut link).await;
                    }
                    continue;
                }
                request = receiver.recv() => request,
                frame = active.channel.stream.next() => {
                    if let Some(frame)=frame {
                        let _ = active.channel.handle_event(&frame).await;
                    } else {
                        MUSIC_SCREEN_OPEN.store(false, Ordering::Relaxed);
                        last_music = None;
                        close(&mut link).await;
                    }
                    continue;
                }
                // Check once after setup. A rejected session can still have a live
                // Bluetooth link. Avoid an endless automatic full-sync loop.
                _ = tokio::time::sleep_until(check_at.unwrap_or_else(Instant::now)), if check_at.is_some() => {
                    active.check_at = None;
                    if active.session_rejected(Duration::from_secs(3)).await {
                        active.expired = true;
                        EXPIRED.store(true, Ordering::Relaxed);
                    }
                    continue;
                }
                _ = tokio::time::sleep(Duration::from_secs(2)), if music_open && !active.expired => {
                    let info = mpris::active().unwrap_or_else(|_| mpris::idle_info());
                    if last_music.as_ref() != Some(&info) {
                        if send_music_on_channel(&mut active.channel, &active.key, &info).await.is_ok() {
                            last_music = Some(info);
                        } else {
                            MUSIC_SCREEN_OPEN.store(false, Ordering::Relaxed);
                        }
                    }
                    continue;
                }
                _ = tokio::time::sleep(Duration::from_secs(5)) => {
                    if !active.alive().await {
                        MUSIC_SCREEN_OPEN.store(false, Ordering::Relaxed);
                        last_music = None;
                        close(&mut link).await;
                    }
                    continue;
                }
            }
        } else {
            MUSIC_SCREEN_OPEN.store(false, Ordering::Relaxed);
            last_music = None;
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
        EXPIRED.store(
            link.as_ref().is_some_and(|active| active.expired),
            Ordering::Relaxed,
        );
        CONNECTED.store(link.is_some(), Ordering::Relaxed);
        let _ = request.reply.send(result);
    }
    close(&mut link).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_setup_requires_explicit_confirmation_and_gates_optional_field() {
        assert_eq!(offline_payload(&[]), [1, 1, 0]);
        let mut ext = vec![1, 22];
        ext.resize(24, 0);
        ext[23] = 16;
        assert_eq!(offline_payload(&ext), [1, 1, 0, 3, 1, 1]);
        assert!(confirm_offline(&[2, 1, 0]).is_ok());
        assert!(confirm_offline(&[2, 1, 1]).is_err());
        assert!(confirm_offline(&[2, 1, 4]).is_err());
        assert!(confirm_offline(&[2, 1, 0, 127, 4, 0, 1, 0x86, 0xa4]).is_err());
        assert!(confirm_offline(&[]).is_err());
    }

    #[test]
    fn init_handshake_payloads_encode_expected_tlvs() -> Result<()> {
        let rev_bytes = reverse_capabilities_payload();
        let rev = fitness::fields(&rev_bytes)?;
        assert_eq!(
            find_tlv(&rev, 0x01),
            Some(&[0xFD, 0xF7, 0x33, 0xFA, 0x29, 0x37][..])
        );
        let setup_bytes = setup_device_status_payload("Band Test");
        let setup = fitness::fields(&setup_bytes)?;
        assert_eq!(find_tlv(&setup, 0x01), Some(&[0x01][..]));
        assert_eq!(find_tlv(&setup, 0x02), Some(&b"Band Test"[..]));
        assert_eq!(find_tlv(&setup, 0x03), Some(&[0x00][..]));
        Ok(())
    }

    #[test]
    fn first_setup_payloads_and_agreement_confirmation_match_protocol() -> Result<()> {
        let tag_bytes = product_info_tags();
        let tags = fitness::fields(&tag_bytes)?;
        assert_eq!(tags.len(), 15);
        assert_eq!(tags.first().map(|(tag, _)| *tag), Some(1));
        assert_eq!(tags.last().map(|(tag, _)| *tag), Some(35));

        let service_bytes = service_list_payload();
        let services = fitness::fields(&service_bytes)?;
        assert_eq!(find_tlv(&services, 1).map(|v| v.len()), Some(43));

        let agreement_bytes = accept_agreement_payload(1_700_000_000_000);
        let agreement = fitness::fields(&agreement_bytes)?;
        let list = find_tlv(&agreement, 0x81).context("missing agreement list")?;
        let entries = fitness::fields(list)?;
        assert_eq!(entries.len(), 3);
        let names: Vec<_> = entries
            .iter()
            .map(|(tag, value)| {
                assert_eq!(*tag, 0x82);
                let item = fitness::fields(value).unwrap();
                assert_eq!(find_tlv(&item, 0x04), Some(&[0x01][..]));
                assert_eq!(find_tlv(&item, 0x05), Some(&b"20230508-20230508-0-0"[..]));
                assert_eq!(find_tlv(&item, 0x06), Some(&b"1700000000000"[..]));
                std::str::from_utf8(find_tlv(&item, 0x03).unwrap())
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                "software_update_service_statement",
                "device_information_management",
                "user_license_agreement",
            ]
        );
        assert!(confirm_agreement(&[0x7f, 4, 0, 1, 0x86, 0xa0]).is_ok());
        assert!(confirm_agreement(&[0x7f, 4, 0, 1, 0x86, 0xa4]).is_err());
        assert!(confirm_agreement(&[]).is_err());
        Ok(())
    }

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
    #[ignore = "checks encrypted session reuse or recovery after 35 seconds"]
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
                    active.probe_session().await?;
                    let deadline = Instant::now() + Duration::from_secs(35);
                    while let Ok(Some(frame)) =
                        timeout_at(deadline, active.channel.stream.next()).await
                    {
                        active.channel.handle_event(&frame).await?;
                        if Instant::now() >= deadline {
                            break;
                        }
                    }
                    ensure!(active.alive().await, "Bağlantı kesildi.");
                    let check = active.probe_session().await;
                    if active.offline {
                        check?;
                    } else {
                        active.expired = check.as_ref().is_err_and(is_session_rejected);
                    }
                    ensure!(
                        run_request(&band, false, SessionTask::Battery, &mut link)
                            .await?
                            .battery
                            .is_some(),
                        "İkinci pil sorgusu yanıtlanmadı."
                    );
                    link.as_mut()
                        .context("HiChain oturumu yok.")?
                        .probe_session()
                        .await?;
                    Ok(())
                }
                .await;
                close(&mut link).await;
                response
            })
    }

    #[test]
    #[ignore = "probes Band 10 service 0x01 init handshake commands and async events"]
    fn paired_band_init_handshake_probe() -> Result<()> {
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
                    let cmds = supported_commands(
                        &mut active.channel,
                        &active.key,
                        1,
                        &[0x30, 0x31, 0x32, 0x35, 0x37, 0x38, 0x3d, 0x3e, 0x3f],
                    )
                    .await;
                    println!("supported 0x01 cmds: {cmds:02x?}");
                    if let Ok(ext) =
                        exchange_decrypted(&mut active.channel, &active.key, 1, 0x37, &[1, 0]).await
                    {
                        println!(
                            "ext bits: 109={}, 182={}",
                            extended_capability(&ext, 109),
                            extended_capability(&ext, 182)
                        );
                    }
                    // Listen briefly for any unsolicited frames from the band.
                    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
                    while let Ok(Some(frame)) = timeout(
                        deadline.saturating_duration_since(tokio::time::Instant::now()),
                        active.channel.stream.next(),
                    )
                    .await
                    {
                        if let Some(&[0, svc, cmd]) = frame.get(3..6) {
                            println!(
                                "async frame: svc=0x{svc:02x} cmd=0x{cmd:02x} len={}",
                                frame.len()
                            );
                        }
                        let _ = active.channel.handle_event(&frame).await;
                    }
                    active.probe_session().await?;
                    let bat = active.execute(SessionTask::Battery).await?;

                    ensure!(bat.battery.is_some(), "Sonraki pil okuması başarısız.");
                    Ok(())
                }
                .await;
                close(&mut link).await;
                response
            })
    }
}
