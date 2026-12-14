// Huawei FileUpload and WatchfaceConfirm, based on Gadgetbridge (see NOTICE).
use super::*;
use hichain::tlv;
const FILE: u8 = 0x28;
const OK: u32 = 100_000;
const VERSION: &str = "1.0.0";

pub async fn upload_watchface(
    band: Band,
    package: hwt::Package,
    progress: Arc<AtomicU8>,
) -> Result<()> {
    status_with_task(
        band,
        false,
        SessionTask::UploadWatchface(package.data, progress),
    )
    .await?;
    Ok(())
}

// FileUpload is outside DeviceConfig.SupportedCommands. Use the actual
// WatchfaceParams response and require a fresh inventory before writing.
pub(super) async fn parameters(
    channel: &mut Channel,
    key: &[u8],
) -> Result<((u32, u32), Option<u8>)> {
    let plain = exchange_decrypted(
        channel,
        key,
        SVC_WATCHFACE,
        WATCHFACE_CMD_PARAMS,
        &[1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 0x0e, 0, 0x0f, 0],
    )
    .await?;
    let fields = fitness::fields(&plain)?;
    let width = number(&fields, 2)?;
    let height = number(&fields, 3)?;
    let kind = find_tlv(&fields, 4)
        .and_then(be_uint)
        .and_then(|k| u8::try_from(k).ok());
    Ok(((width, height), kind))
}

async fn inventory(channel: &mut Channel, key: &[u8]) -> Result<Vec<Watchface>> {
    let plain = exchange_decrypted(
        channel,
        key,
        SVC_WATCHFACE,
        WATCHFACE_CMD_LIST,
        &[1, 0, 6, 1, 3],
    )
    .await?;
    parse_watchfaces(&plain)
}

fn matches_name(face: &Watchface, name: &str) -> bool {
    face.file_name.split('_').next() == Some(name)
}

pub(super) async fn install(
    channel: &mut Channel,
    key: &[u8],
    data: &[u8],
    progress: &AtomicU8,
) -> Result<()> {
    let (screen, kind) = parameters(channel, key).await?;
    ensure!(
        screen == hwt::SCREEN && kind.is_some_and(|v| v != 0),
        tr!(
            "Band did not report a compatible watch face format.",
            "Bileklik uyumlu kadran biçimi bildirmedi."
        )
    );
    let faces = inventory(channel, key).await?;
    ensure!(
        !faces.is_empty(),
        tr!(
            "Cannot check installed watch faces.",
            "Yüklü kadranlar kontrol edilemedi."
        )
    );
    let name = loop {
        let value = u32::from_be_bytes(hichain::random::<4>()?) % 100_000_000;
        let name = format!("2{value:08}");
        if !faces.iter().any(|f| matches_name(f, &name)) {
            break name;
        }
    };
    transfer(channel, key, &name, data, progress).await?;
    let mut activated = false;
    for delay in [300, 800, 1500, 2000] {
        tokio::time::sleep(Duration::from_millis(delay)).await;
        let list = inventory(channel, key).await?;
        if let Some(face) = list.iter().find(|f| matches_name(f, &name) && !f.factory) {
            if face.current {
                progress.store(100, Ordering::Relaxed);
                return Ok(());
            }
            if !activated {
                watchface_operation(channel, key, &face.file_name, &face.version, 1)
                    .await
                    .context(tr!(
                        "Installed. Could not activate the watch face.",
                        "Kadran kuruldu ancak etkinleştirilemedi."
                    ))?;
                activated = true;
            }
        }
    }
    ensure!(
        !activated,
        tr!(
            "Installed. Check activation in Watch faces.",
            "Kadran kuruldu. Kadranlar sekmesinden etkinliğini kontrol et."
        )
    );
    anyhow::bail!(tr!(
        "Transfer finished but the band did not list the new watch face. Refresh before retrying.",
        "Aktarım bitti ancak yeni kadran listede görünmedi. Tekrar denemeden önce listeyi yenile."
    ))
}

fn number(fields: &[(u8, &[u8])], tag: u8) -> Result<u32> {
    find_tlv(fields, tag).and_then(be_uint).context(tr!(
        "Invalid upload parameters.",
        "Geçersiz aktarım parametreleri."
    ))
}

trait Transport {
    async fn write(&mut self, packet: Vec<u8>) -> Result<()>;
    async fn next_upload(&mut self) -> Result<Vec<u8>>;
}

impl Transport for Channel {
    async fn write(&mut self, packet: Vec<u8>) -> Result<()> {
        self.send(packet).await
    }
    async fn next_upload(&mut self) -> Result<Vec<u8>> {
        while let Some(frame) = self.stream.next().await {
            if matches!(
                frame.get(3..6),
                Some([0, FILE, 2..=8] | [0, SVC_WATCHFACE, 5])
            ) {
                return Ok(frame);
            }
            let _ = self.handle_event(&frame).await;
        }
        anyhow::bail!(tr!(
            "Bluetooth disconnected.",
            "Bluetooth bağlantısı kesildi."
        ))
    }
}

fn check_status(fields: &[(u8, &[u8])], cmd: u8) -> Result<()> {
    if find_tlv(fields, 0x7f).is_some() {
        let code = number(fields, 0x7f)?;
        if code != OK && code != 0 {
            let reason = match code {
                140004 => tr!(
                    "Watch face limit reached.",
                    "Kadran sayısı sınırına ulaşıldı."
                ),
                140008 => tr!("Already installed.", "Bu kadran zaten yüklü."),
                140009 => tr!("Not enough space.", "Yeterli alan yok."),
                _ => tr!("Band rejected the upload.", "Bileklik yüklemeyi reddetti."),
            };
            anyhow::bail!("{reason} ({cmd:02X} · {code})");
        }
    }
    ensure!(
        cmd != 8,
        tr!(
            "Band cancelled the upload.",
            "Bileklik yüklemeyi iptal etti."
        )
    );
    Ok(())
}

async fn transfer(
    link: &mut impl Transport,
    key: &[u8],
    name: &str,
    data: &[u8],
    progress: &AtomicU8,
) -> Result<()> {
    let mut info = Vec::new();
    tlv(&mut info, 1, format!("{name}_{VERSION}").as_bytes());
    tlv(&mut info, 2, &(data.len() as u32).to_be_bytes());
    tlv(&mut info, 3, &[1]);
    tlv(&mut info, 5, name.as_bytes());
    tlv(&mut info, 6, VERSION.as_bytes());
    link.write(encrypted_packet(key, FILE, 2, &info)?).await?;
    let mut file_id = None;
    let mut unit = 0;
    let mut encrypt = true;
    let mut completed = false;
    let mut sent = 0;
    let invalid = tr!(
        "Unexpected watch face upload response.",
        "Beklenmeyen kadran yükleme yanıtı."
    );
    loop {
        // Some devices only report 28/07. Verify via inventory in both cases.
        let wait = Duration::from_secs(if completed { 6 } else { 30 });
        let frame = match timeout(wait, link.next_upload()).await {
            Ok(result) => result?,
            Err(_) if completed => return Ok(()),
            Err(_) => anyhow::bail!(tr!(
                "Band stopped responding during upload.",
                "Yükleme sırasında bileklik yanıt vermedi."
            )),
        };
        ensure!(frame.len() >= 8, invalid);
        let (svc, cmd) = (frame[4], frame[5]);
        let decrypted = decrypt_service_frame(key, &frame, svc, cmd)?;
        let body = decrypted
            .as_deref()
            .map_or(&frame[6..frame.len() - 2], Vec::as_slice);
        let fields = fitness::fields(body)?;
        check_status(&fields, cmd)?;
        let mut reply = Vec::new();
        if svc == SVC_WATCHFACE {
            ensure!(
                completed
                    && find_tlv(&fields, 1) == Some(name.as_bytes())
                    && find_tlv(&fields, 2) == Some(VERSION.as_bytes()),
                invalid
            );
            tlv(&mut reply, 1, name.as_bytes());
            tlv(&mut reply, 2, VERSION.as_bytes());
            tlv(&mut reply, 0x7f, &OK.to_be_bytes());
            link.write(encrypted_packet(key, svc, cmd, &reply)?).await?;
            return Ok(());
        }
        ensure!(!completed, invalid);
        if let Some(id) = file_id
            && find_tlv(&fields, 1).is_some()
        {
            ensure!(number(&fields, 1)? == u32::from(id), invalid);
        }
        match cmd {
            2 => {
                ensure!(
                    file_id.is_none() && find_tlv(&fields, 0x7f).is_some(),
                    invalid
                );
                continue;
            }
            3 => {
                ensure!(unit == 0, invalid);
                let id = u8::try_from(number(&fields, 1)?)?;
                file_id = Some(id);
                tlv(&mut reply, 1, &[id]);
                tlv(&mut reply, 3, &openssl::sha::sha256(data));
            }
            4 => {
                let id = file_id.context(invalid)?;
                ensure!(unit == 0, invalid);
                unit = number(&fields, 5)? as usize;
                ensure!((1..=MAX_PACKET_SIZE - 64).contains(&unit), invalid);
                if find_tlv(&fields, 8).is_some() {
                    sent = number(&fields, 8)? as usize;
                    ensure!(sent <= data.len(), invalid);
                }
                encrypt = match find_tlv(&fields, 9) {
                    None | Some([0]) => true,
                    Some([1]) => false,
                    _ => anyhow::bail!(invalid),
                };
                tlv(&mut reply, 0x7f, &OK.to_be_bytes());
                tlv(&mut reply, 1, &[id]);
                if !encrypt {
                    tlv(&mut reply, 9, &[1]);
                }
            }
            5 => {
                let id = file_id.context(invalid)?;
                let offset = number(&fields, 2)? as usize;
                let size = number(&fields, 3)? as usize;
                let end = offset.saturating_add(size).min(data.len());
                ensure!(
                    unit > 0
                        && offset <= sent
                        && offset < end
                        && (end - offset).div_ceil(unit) <= 256,
                    invalid
                );
                for (index, chunk) in data[offset..end].chunks(unit).enumerate() {
                    let start = offset + index * unit;
                    let mut payload = vec![id, index as u8];
                    payload.extend_from_slice(&(start as u32).to_be_bytes());
                    payload.extend_from_slice(chunk);
                    let frame = if encrypt {
                        encrypted_packet(key, FILE, 6, &payload)?
                    } else {
                        packet(FILE, 6, &payload)
                    };
                    link.write(frame).await?;
                    sent = sent.max(start + chunk.len());
                    progress.store((sent * 98 / data.len()) as u8, Ordering::Relaxed);
                }
                continue;
            }
            7 => {
                let id = file_id.context(invalid)?;
                ensure!(sent == data.len(), invalid);
                tlv(&mut reply, 0x7f, &OK.to_be_bytes());
                tlv(&mut reply, 1, &[id]);
                completed = true;
                progress.store(99, Ordering::Relaxed);
            }
            _ => anyhow::bail!(invalid),
        }
        link.write(encrypted_packet(key, FILE, cmd, &reply)?)
            .await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    const KEY: &[u8] = &[42; 32];
    const NAME: &str = "200000001";
    const DATA: &[u8] = b"abcdefghij";
    #[derive(Default)]
    struct Mock {
        incoming: VecDeque<Vec<u8>>,
        sent: Vec<Vec<u8>>,
    }
    impl Transport for Mock {
        async fn write(&mut self, frame: Vec<u8>) -> Result<()> {
            self.sent.push(frame);
            Ok(())
        }
        async fn next_upload(&mut self) -> Result<Vec<u8>> {
            if let Some(frame) = self.incoming.pop_front() {
                return Ok(frame);
            }
            std::future::pending().await
        }
    }

    fn scripted(plain: bool) -> Result<Mock> {
        let mut device = Mock::default();
        for (cmd, bytes) in [
            (2, vec![127, 4, 0, 1, 0x86, 0xa0]),
            (3, vec![1, 1, 42]),
            (4, vec![1, 1, 42, 5, 2, 0, 4, 9, 1, u8::from(plain)]),
            (5, vec![1, 1, 42, 2, 1, 0, 3, 1, 6]),
            (5, vec![1, 1, 42, 2, 1, 6, 3, 1, 6]),
            (7, vec![1, 1, 42, 2, 1, 0]),
        ] {
            device
                .incoming
                .push_back(encrypted_packet(KEY, FILE, cmd, &bytes)?);
        }
        Ok(device)
    }

    #[tokio::test(start_paused = true)]
    async fn upload_follows_band_windows_and_confirms_only_matching_face() -> Result<()> {
        for plain in [true, false] {
            let mut device = scripted(plain)?;
            if !plain {
                let mut confirmation = Vec::new();
                tlv(&mut confirmation, 1, NAME.as_bytes());
                tlv(&mut confirmation, 2, VERSION.as_bytes());
                device
                    .incoming
                    .push_back(encrypted_packet(KEY, SVC_WATCHFACE, 5, &confirmation)?);
            }
            let progress = AtomicU8::new(0);
            transfer(&mut device, KEY, NAME, DATA, &progress).await?;
            assert_eq!(progress.load(Ordering::Relaxed), 99);
            let commands: Vec<_> = device.sent.iter().map(|p| p[5]).collect();
            assert_eq!(
                commands,
                if plain {
                    vec![2, 3, 4, 6, 6, 6, 7]
                } else {
                    vec![2, 3, 4, 6, 6, 6, 7, 5]
                }
            );
            let info = decrypt_service_frame(KEY, &device.sent[0], FILE, 2)?.unwrap();
            assert_eq!(
                find_tlv(&fitness::fields(&info)?, 1),
                Some(b"200000001_1.0.0".as_slice())
            );
            let hash = decrypt_service_frame(KEY, &device.sent[1], FILE, 3)?.unwrap();
            assert_eq!(
                find_tlv(&fitness::fields(&hash)?, 3),
                Some(openssl::sha::sha256(DATA).as_slice())
            );
            for (packet, expected) in device.sent[3..6].iter().zip([
                b"*\0\0\0\0\0abcd".as_slice(),
                b"*\x01\0\0\0\x04ef",
                b"*\0\0\0\0\x06ghij",
            ]) {
                if plain {
                    assert_eq!(&packet[6..packet.len() - 2], expected);
                } else {
                    assert_eq!(
                        decrypt_service_frame(KEY, packet, FILE, 6)?
                            .unwrap()
                            .as_slice(),
                        expected
                    );
                }
            }
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn rejects_wrong_id_gaps_bad_units_unrelated_confirm_and_timeout() -> Result<()> {
        for (index, cmd, payload) in [
            (2, 4, vec![1, 1, 42, 5, 1, 0]),
            (3, 5, vec![1, 1, 41, 2, 1, 0, 3, 1, 6]),
            (3, 5, vec![2, 1, 9, 3, 1, 6]),
            (3, 5, vec![2, 1, 0, 3, 1, 0]),
            (3, 7, vec![1, 1, 42]),
        ] {
            let mut mock = scripted(false)?;
            mock.incoming[index] = encrypted_packet(KEY, FILE, cmd, &payload)?;
            assert!(
                transfer(&mut mock, KEY, NAME, DATA, &AtomicU8::new(0))
                    .await
                    .is_err()
            );
            assert!(mock.sent.iter().all(|frame| frame[5] != 6));
        }
        let mut mock = scripted(false)?;
        mock.incoming
            .push_back(encrypted_packet(KEY, SVC_WATCHFACE, 5, &[1, 1, 2])?);
        assert!(
            transfer(&mut mock, KEY, NAME, DATA, &AtomicU8::new(0))
                .await
                .is_err()
        );
        assert_eq!(mock.sent.last().unwrap()[5], 7);
        assert!(
            transfer(&mut Mock::default(), KEY, NAME, DATA, &AtomicU8::new(0))
                .await
                .is_err()
        );
        Ok(())
    }

    #[tokio::test]
    async fn rejection_stops_before_file_data() -> Result<()> {
        let mut mock = scripted(false)?;
        let mut response = Vec::new();
        tlv(&mut response, 127, &140009u32.to_be_bytes());
        mock.incoming[0] = packet(FILE, 2, &response);
        let error = transfer(&mut mock, KEY, NAME, DATA, &AtomicU8::new(0))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("140009"));
        assert_eq!(mock.sent.len(), 1);
        Ok(())
    }
}
