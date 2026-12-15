// Apple Media Service and Apple Notification Center Service, see ios/README.md.
use super::{MUSIC_MAX_VOLUME, MusicInfo, PlaybackState};
use anyhow::Result;
use bluer::{
    Address, Uuid,
    adv::Advertisement,
    gatt::{local::*, remote},
};
use futures_util::StreamExt;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::mpsc;

const SERVICE: Uuid = Uuid::from_u128(0x66ea309d_f26d_474f_8045_0a347ef04810);
const INPUT: Uuid = Uuid::from_u128(0x66ea309d_f26d_474f_8045_0a347ef04811);
const REMOTE: u128 = 0x9b3c81d8_57b1_4a8a_b8df_0e56f7ca51c2;
const UPDATE: u128 = 0x2f7cabce_808d_411f_9a0c_bb92ba96c102;
const SOURCE: u128 = 0x9fbf120d_6301_42d9_8c58_25e699a21dbd;
const ACTION: u128 = 0x69d1d8f3_45e1_49a8_9821_9bbdfdaad9d9;
const PLAYER: &str = "iphone:ams";

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Call {
    pub uid: [u8; 4],
    pub flags: u8,
}
impl Call {
    pub fn allows(self, negative: bool) -> bool {
        self.flags & (8 << u8::from(negative)) != 0
    }
    fn packet(self, negative: bool) -> [u8; 6] {
        let [a, b, c, d] = self.uid;
        [2, a, b, c, d, u8::from(negative)]
    }
}

fn event(current: &mut Option<Call>, data: &[u8]) {
    let &[kind, flags, category, _, a, b, c, d] = data else {
        return;
    };
    let uid = [a, b, c, d];
    if kind == 2 || category != 1 {
        if current.is_some_and(|c| c.uid == uid) {
            *current = None;
        }
    } else if kind <= 1 && flags & 4 == 0 {
        *current = Some(Call { uid, flags });
    }
}

enum Command {
    Approve(u32),
    Music(u8),
    Call(Call, bool),
}
#[derive(Default, Clone, PartialEq)]
pub struct Status {
    pub code: Option<u32>,
    pub connected: bool,
    pub music: bool,
    pub calls: bool,
    pub incoming: Option<Call>,
    pub error: String,
    pub samples: usize,
}
#[derive(Default)]
struct State {
    status: Status,
    peer: Option<Address>,
    options: u8,
    track: Option<MusicInfo>,
    tx: Option<mpsc::Sender<Command>>,
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
}
#[derive(Default, Clone)]
pub struct Bridge(Arc<Mutex<State>>);
static ACTIVE: Mutex<Option<Bridge>> = Mutex::new(None);

pub fn bridge_active() -> bool {
    crate::companion::ACTIVE.load(std::sync::atomic::Ordering::Acquire)
        || ACTIVE.lock().unwrap().as_ref().is_some_and(Bridge::active)
}

pub(super) fn track() -> Option<MusicInfo> {
    ACTIVE
        .lock()
        .unwrap()
        .as_ref()?
        .0
        .lock()
        .unwrap()
        .track
        .clone()
}
pub(super) fn selected(name: &str) -> bool {
    name == PLAYER
}
pub(super) fn control(button: Option<u8>, volume: Option<u8>) {
    if let Some(bridge) = ACTIVE.lock().unwrap().as_ref()
        && let state = bridge.0.lock().unwrap()
        && let Some(info) = state.track.as_ref()
    {
        let command = match button {
            Some(1) => 0,
            Some(2) => 1,
            Some(3) => 4,
            Some(4) => 3,
            Some(5) => 5,
            Some(6) => 6,
            _ if volume.is_some_and(|v| v > info.volume) => 5,
            _ if volume.is_some_and(|v| v < info.volume) => 6,
            _ => return,
        };
        if let Some(tx) = state.tx.as_ref() {
            let _ = tx.try_send(Command::Music(command));
        }
    }
}

fn update(info: &mut MusicInfo, bytes: &[u8]) {
    let [entity, attr, _, value @ ..] = bytes else {
        return;
    };
    let value = String::from_utf8_lossy(value);
    match (*entity, *attr) {
        (2, 0) => info.artist = value.chars().take(48).collect(),
        (2, 2) => info.title = value.chars().take(80).collect(),
        (0, 1) => {
            info.state = if value.split(',').next() == Some("1") {
                PlaybackState::Playing
            } else {
                PlaybackState::Paused
            }
        }
        (0, 2) => {
            if let Ok(v) = value.parse::<f64>()
                && v.is_finite()
            {
                info.volume = (v.clamp(0., 1.) * f64::from(MUSIC_MAX_VOLUME)).round() as u8;
            }
        }
        _ => {}
    }
}

impl Bridge {
    pub fn status(&self) -> Status {
        self.0.lock().unwrap().status.clone()
    }
    pub fn active(&self) -> bool {
        self.0.lock().unwrap().tx.is_some()
    }
    fn send(&self, cmd: Command) {
        if let Some(tx) = &self.0.lock().unwrap().tx {
            let _ = tx.try_send(cmd);
        }
    }
    pub fn approve(&self, code: u32) {
        self.send(Command::Approve(code))
    }
    pub fn answer(&self, call: Call, negative: bool) {
        self.send(Command::Call(call, negative))
    }
    pub fn stop(&self) {
        let mut s = self.0.lock().unwrap();
        s.tx = None;
        s.cancel.take();
        s.track = None;
        s.status = Status::default();
    }
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel(16);
        let bridge = Self::default();
        bridge.0.lock().unwrap().tx = Some(tx);
        let (cancel, stop) = tokio::sync::oneshot::channel();
        bridge.0.lock().unwrap().cancel = Some(cancel);
        *ACTIVE.lock().unwrap() = Some(bridge.clone());
        let worker = bridge.clone();
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(async {
                        tokio::select! {biased; _=stop=>Ok(()), r=worker.run(rx)=>r}
                    })
                });
            let mut s = worker.0.lock().unwrap();
            *s = State::default();
            if let Err(err) = result {
                s.status.error = err.to_string();
            }
        });
        bridge
    }

    async fn input(&self, addr: Address, data: Vec<u8>) -> ReqResult<()> {
        {
            let mut s = self.0.lock().unwrap();
            if s.tx.is_none() || s.peer.is_some_and(|p| p != addr) {
                return Err(ReqError::NotAuthorized);
            }
            if let [0, flags @ 0..=3, a, b, c, d] = data[..] {
                let code = u32::from_le_bytes([a, b, c, d]);
                if !(100000..=999999).contains(&code) || s.status.connected || s.peer.is_some() {
                    return Err(ReqError::NotPermitted);
                }
                s.peer = Some(addr);
                s.options = flags;
                s.status.code = Some(code);
                return Ok(());
            }
            if !s.status.connected || data.first() != Some(&1) {
                return Err(ReqError::NotAuthorized);
            }
        }
        let count = (data.len() - 1) / 12;
        tokio::task::spawn_blocking(move || crate::route::receive(&data[1..]))
            .await
            .map_err(|_| ReqError::Failed)?
            .map_err(|_| ReqError::Failed)?;
        self.0.lock().unwrap().status.samples += count;
        Ok(())
    }

    async fn run(&self, mut rx: mpsc::Receiver<Command>) -> Result<()> {
        let adapter = bluer::Session::new().await?.default_adapter().await?;
        let bridge = self.clone();
        let _app = adapter
            .serve_gatt_application(Application {
                services: vec![Service {
                    uuid: SERVICE,
                    primary: true,
                    characteristics: vec![Characteristic {
                        uuid: INPUT,
                        write: Some(CharacteristicWrite {
                            write: true,
                            encrypt_write: true,
                            method: CharacteristicWriteMethod::Fun(Box::new(move |data, req| {
                                let bridge = bridge.clone();
                                Box::pin(async move {
                                    if req.offset != 0 || req.prepare_authorize {
                                        return Err(ReqError::NotPermitted);
                                    }
                                    bridge.input(req.device_address, data).await
                                })
                            })),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            })
            .await?;
        let adv = adapter
            .advertise(Advertisement {
                service_uuids: [SERVICE].into(),
                local_name: Some("BandPC".into()),
                discoverable: Some(true),
                ..Default::default()
            })
            .await?;
        let Some(Command::Approve(code)) =
            tokio::time::timeout(Duration::from_secs(180), rx.recv())
                .await
                .map_err(|_| {
                    anyhow::anyhow!(tr!(
                        "Connection timed out. Try again.",
                        "Bağlantı süresi doldu. Tekrar dene."
                    ))
                })?
        else {
            return Ok(());
        };
        drop(adv);
        let (addr, options) = {
            let s = self.0.lock().unwrap();
            anyhow::ensure!(s.status.code == Some(code), "PIN");
            (s.peer.unwrap(), s.options)
        };
        let device = adapter.device(addr)?;
        anyhow::ensure!(
            device.is_connected().await? && device.is_paired().await?,
            "{}",
            tr!("Pair the iPhone first.", "Önce iPhone’u eşleştir.")
        );
        {
            let mut s = self.0.lock().unwrap();
            s.status.code = None;
            s.status.connected = true;
        }
        let mut chars = std::collections::HashMap::new();
        if let Ok(Ok(services)) =
            tokio::time::timeout(Duration::from_secs(12), device.services()).await
        {
            for svc in services {
                for ch in svc.characteristics().await.unwrap_or_default() {
                    if let Ok(id) = ch.uuid().await {
                        chars.insert(id.as_u128(), ch);
                    }
                }
            }
        }
        let mut calls = if options & 2 != 0 {
            subscribe(chars.get(&SOURCE)).await
        } else {
            None
        };
        let mut music = if options & 1 != 0 {
            subscribe(chars.get(&UPDATE)).await
        } else {
            None
        };
        let media = music.is_some()
            && chars.contains_key(&REMOTE)
            && write(&chars[&UPDATE], &[2, 0, 2]).await.is_ok()
            && write(&chars[&UPDATE], &[0, 1, 2]).await.is_ok();
        {
            let mut s = self.0.lock().unwrap();
            s.status.calls = calls.is_some() && chars.contains_key(&ACTION);
            s.status.music = media;
            if media {
                s.track = Some(MusicInfo {
                    player: Some(PLAYER.into()),
                    artist: String::new(),
                    title: "iPhone".into(),
                    volume: 7,
                    state: PlaybackState::Unknown,
                });
            }
        }
        let mut check = tokio::time::interval(Duration::from_secs(2));
        loop {
            tokio::select! {
                _=check.tick()=>if !device.is_connected().await? {break},
                data=next(&mut calls)=>{
                    let mut s=self.0.lock().unwrap();
                    if let Some(bytes)=data {event(&mut s.status.incoming,&bytes);}
                    else {calls=None;s.status.calls=false;s.status.incoming=None;}
                },
                data=next(&mut music)=>{
                    let mut s=self.0.lock().unwrap();
                    if let Some(bytes)=data {if let Some(track)=&mut s.track {update(track,&bytes)}}
                    else {music=None;s.track=None;s.status.music=false;}
                },
                cmd=rx.recv()=>{
                    let (id,payload)=match cmd {
                        None=>break,
                        Some(Command::Call(call,negative)) if self.status().incoming==Some(call) && call.allows(negative)=>(ACTION,call.packet(negative).to_vec()),
                        Some(Command::Music(command)) if media=>(REMOTE,vec![command]),
                        _=>continue,
                    };
                    if let Some(ch)=chars.get(&id) {
                        let result=write(ch,&payload).await;
                        self.0.lock().unwrap().status.error=result.err().map(|e|e.to_string()).unwrap_or_default();
                    }
                }
            }
        }
        Ok(())
    }
}

type Events = std::pin::Pin<Box<dyn futures_util::Stream<Item = Vec<u8>>>>;
async fn subscribe(ch: Option<&remote::Characteristic>) -> Option<Events> {
    Some(Box::pin(ch?.notify().await.ok()?))
}
async fn next(stream: &mut Option<Events>) -> Option<Vec<u8>> {
    match stream {
        Some(s) => s.next().await,
        None => std::future::pending().await,
    }
}
async fn write(ch: &remote::Characteristic, data: &[u8]) -> bluer::Result<()> {
    ch.write_ext(
        data,
        &remote::CharacteristicWriteRequest {
            op_type: bluer::gatt::WriteOp::Request,
            ..Default::default()
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancs_filters_categories_and_tracks_actions_by_uid() {
        let mut call = None;
        for bytes in [
            &[0, 24, 2, 1, 1, 2, 3, 4][..],
            &[0, 28, 1, 1, 1, 2, 3, 4],
            &[0, 24, 1],
        ] {
            event(&mut call, bytes);
            assert!(call.is_none());
        }
        event(&mut call, &[0, 8, 1, 1, 1, 2, 3, 4]);
        assert!(call.unwrap().allows(false));
        assert!(!call.unwrap().allows(true));
        event(&mut call, &[1, 24, 1, 1, 1, 2, 3, 4]);
        event(&mut call, &[2, 0, 1, 0, 9, 2, 3, 4]);
        let active = call.unwrap();
        assert!(active.allows(true));
        assert_eq!(active.packet(true), [2, 1, 2, 3, 4, 1]);
        assert_eq!(active.packet(false), [2, 1, 2, 3, 4, 0]);
        event(&mut call, &[2, 0, 1, 0, 1, 2, 3, 4]);
        assert!(call.is_none());
    }

    #[test]
    fn ams_reads_playback_track_and_volume() {
        let mut track = MusicInfo {
            player: Some(PLAYER.into()),
            artist: String::new(),
            title: String::new(),
            volume: 0,
            state: PlaybackState::Unknown,
        };
        update(&mut track, b"\x02\x00\x00artist");
        update(&mut track, b"\x02\x02\x00song");
        update(&mut track, b"\x00\x01\x001,1,120");
        update(&mut track, b"\x00\x02\x000.8");
        assert!(track.state == PlaybackState::Playing);
        assert_eq!(track.volume, 12);
        assert_eq!(track.title, "song");
        assert_eq!(track.artist, "artist");
    }

    #[tokio::test]
    async fn rejects_gps_before_approval_or_from_another_phone() {
        let b = Bridge::default();
        let (tx, _rx) = mpsc::channel(2);
        b.0.lock().unwrap().tx = Some(tx);
        let a = Address([0; 6]);
        assert!(b.input(a, vec![0, 0, 0, 0, 0, 0]).await.is_err());
        b.input(a, vec![0, 3, 64, 226, 1, 0]).await.unwrap();
        assert_eq!(b.status().code, Some(123456));
        assert!(b.input(a, vec![1; 13]).await.is_err());
        b.0.lock().unwrap().status.connected = true;
        assert!(b.input(Address([1; 6]), vec![1; 13]).await.is_err());
        b.stop();
        assert!(b.input(a, vec![1; 13]).await.is_err());
    }
}
