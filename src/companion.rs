// Local Open Band 10 sessions. One fresh server challenge per TCP exchange.
// Only the explicitly shared session key crosses the QR boundary, never HiChain.
use crate::{
    archive::{self, Record},
    fitness, route,
};
use anyhow::{Context, Result, ensure};
use openssl::symm::{Cipher, decrypt_aead, encrypt_aead};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr as UnixAddr, UnixListener},
    },
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use zeroize::Zeroizing;
pub static ACTIVE: AtomicBool = AtomicBool::new(false);
const LIMIT: usize = 16 * 1024 * 1024;
pub(crate) const SOURCE: &str = "HUAWEI Band 10 (iPhone)";
const TYPES: &[(&str, &str, &str)] = &[
    ("steps", "HKQuantityTypeIdentifierStepCount", "count"),
    (
        "energy",
        "HKQuantityTypeIdentifierActiveEnergyBurned",
        "kcal",
    ),
    (
        "distance",
        "HKQuantityTypeIdentifierDistanceWalkingRunning",
        "m",
    ),
    ("pulse", "HKQuantityTypeIdentifierHeartRate", "count/min"),
    (
        "resting",
        "HKQuantityTypeIdentifierRestingHeartRate",
        "count/min",
    ),
    ("oxygen", "HKQuantityTypeIdentifierOxygenSaturation", "%"),
    ("stress", "HuaweiBandStress", "score"),
    ("sleep", "HuaweiBandSleep", "stage_code"),
    ("stages", "HuaweiBandTruSleep", "stage_code"),
    ("workout", "HuaweiBandWorkout", "summary"),
    ("score", "HuaweiBandTruSleepScore", "score"),
    ("hrv", "HuaweiBandTruSleepHrv", "ms"),
    ("sleepHeart", "HuaweiBandTruSleepHeartRate", "count/min"),
    ("sleepOxygen", "HuaweiBandTruSleepOxygen", "%"),
    (
        "breathing",
        "HuaweiBandTruSleepBreathingRate",
        "breaths/min",
    ),
    ("wakes", "HuaweiBandTruSleepWakeCount", "count"),
    ("efficiency", "HuaweiBandTruSleepEfficiency", "%"),
    ("latency", "HuaweiBandTruSleepLatency", "raw"),
    ("hrvMin", "HuaweiBandTruSleepHrvBaselineMin", "ms"),
    ("hrvMax", "HuaweiBandTruSleepHrvBaselineMax", "ms"),
    ("hrvChange", "HuaweiBandTruSleepHrvDayToBaseline", "raw"),
];

fn is_summary(kind: &str) -> bool {
    kind.starts_with(fitness::BAND_TRUSLEEP_KIND) && kind != fitness::BAND_TRUSLEEP_KIND
}
pub(crate) fn sample_time(r: &Record) -> i64 {
    if is_summary(&r.kind) { r.end } else { r.start }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct Sample {
    kind: String,
    start: i64,
    end: i64,
    value: i64,
    details: BTreeMap<u16, i64>,
    imported: bool,
}
impl Sample {
    fn to_record(&self) -> Result<Record> {
        let &(_, kind, unit) = TYPES.iter().find(|t| t.0 == self.kind).context("metric")?;
        ensure!(
            !self.imported
                && self.end >= self.start
                && self.end - self.start <= 604800
                && (0..=u32::MAX as i64).contains(&self.value)
                && self
                    .details
                    .values()
                    .all(|v| (0..=u32::MAX as i64).contains(v)),
            "sample"
        );
        let mut start = self.start;
        let mut end = self.end;
        if matches!(self.kind.as_str(), "pulse" | "resting" | "oxygen") {
            end = start;
        }
        if is_summary(kind) {
            start = end - 1;
        }
        let value = match self.kind.as_str() {
            "energy" => format!("{:.3}", self.value as f64 / 1000.),
            "workout" => {
                let d = &self.details;
                let duration = d.get(&18).or(d.get(&9)).copied().unwrap_or(end - start);
                let mut parts = vec![
                    fitness::workout_type_label(u8::try_from(self.value)?).to_string(),
                    format!("{} dk", (duration / 60).max(1)),
                ];
                for (k, suffix) in [(7, "m"), (6, "kcal")] {
                    if let Some(v) = d.get(&k).filter(|v| **v > 0) {
                        parts.push(format!("{v} {suffix}"));
                    }
                }
                if let (Some(a), Some(b)) = (d.get(&101), d.get(&102)) {
                    parts.push(format!("Nabız {a}-{b}"));
                }
                if let Some(v) = d.get(&13) {
                    parts.push(format!("Yük {v}"));
                }
                if let Some(v) = d.get(&17) {
                    parts.push(format!("Toparlanma {v} dk"));
                }
                parts.join(" · ")
            }
            _ => self.value.to_string(),
        };
        Ok(Record {
            source: SOURCE.into(),
            kind: kind.into(),
            unit: unit.into(),
            start,
            end,
            value,
        })
    }
    fn from_record(r: &Record) -> Option<Self> {
        if !r.source.starts_with("HUAWEI Band 10 (") {
            return None;
        }
        let &(kind, _, _) = TYPES.iter().find(|t| t.1 == r.kind && t.2 == r.unit)?;
        let mut details = BTreeMap::new();
        let value = match kind {
            "workout" => {
                let mut parts = r.value.split(" · ");
                let title = parts.next()?;
                for part in parts {
                    if let Some((a, b)) =
                        part.strip_prefix("Nabız ").and_then(|s| s.split_once('-'))
                    {
                        details.insert(101, a.parse().ok()?);
                        details.insert(102, b.parse().ok()?);
                    }
                    for (key, prefix, suffix) in [
                        (7, "", " m"),
                        (6, "", " kcal"),
                        (13, "Yük ", ""),
                        (17, "Toparlanma ", " dk"),
                    ] {
                        if let Some(v) = part
                            .strip_prefix(prefix)
                            .and_then(|s| s.strip_suffix(suffix))
                            .and_then(|v| v.parse::<u32>().ok())
                        {
                            details.insert(key, v as i64);
                        }
                    }
                }
                (0..=255)
                    .find(|&v| fitness::workout_type_label(v) == title)
                    .unwrap_or(0) as i64
            }
            "energy" => (r.value.parse::<f64>().ok()? * 1000.).round() as i64,
            _ => r.value.parse().ok()?,
        };
        if !(0..=u32::MAX as i64).contains(&value) {
            return None;
        }
        Some(Self {
            kind: kind.into(),
            start: sample_time(r),
            end: r.end,
            value,
            details,
            imported: false,
        })
    }
}
fn exchange(
    db: &mut rusqlite::Connection,
    from: i64,
    to: i64,
    rows: &[Sample],
) -> Result<(Vec<Sample>, usize)> {
    ensure!(
        from >= 946684800
            && to > from
            && to - from <= 8 * 86400
            && to <= chrono::Utc::now().timestamp() + 600
            && rows.len() <= 100000,
        "window"
    );
    let local: Vec<_> = archive::records(db, from - 86400, to)?
        .iter()
        .filter_map(Sample::from_record)
        .filter(|r| (from..to).contains(&r.start))
        .collect();
    let mut known: HashSet<_> = local.iter().map(|r| (r.kind.clone(), r.start)).collect();
    let mut additions = vec![];
    for row in rows {
        ensure!((from..to).contains(&row.start), "timestamp");
        if known.insert((row.kind.clone(), row.start)) {
            additions.push(row.to_record()?);
        }
    }
    let count = if additions.is_empty() {
        0
    } else {
        archive::save_activity(db, &additions)?
    };
    Ok((local, count))
}

fn seal(key: &[u8], aad: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0; 12];
    openssl::rand::rand_bytes(&mut nonce)?;
    let mut tag = [0; 16];
    let data = encrypt_aead(
        Cipher::aes_256_gcm(),
        key,
        Some(&nonce),
        aad,
        message,
        &mut tag,
    )?;
    Ok([nonce.as_slice(), &data, &tag].concat())
}
fn open(key: &[u8], aad: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    ensure!((28..=LIMIT).contains(&data.len()), "frame");
    let (body, tag) = data.split_at(data.len() - 16);
    Ok(decrypt_aead(
        Cipher::aes_256_gcm(),
        key,
        Some(&body[..12]),
        aad,
        &body[12..],
        tag,
    )?)
}
#[derive(Deserialize)]
struct Request {
    client: String,
    #[serde(default)]
    remember: bool,
    #[serde(default)]
    background: bool,
    from: i64,
    to: i64,
    rows: Vec<Sample>,
    gps: Option<String>,
    battery: Option<u8>,
    connected: bool,
    control: bool,
    #[serde(default)]
    settings: bool,
    #[serde(default)]
    close: bool,
    options: Option<BTreeMap<String, bool>>,
    #[serde(rename = "liveReading")]
    live_reading: Option<bool>,
    done: u64,
    message: String,
}
#[derive(Serialize, Default)]
struct Reply {
    #[serde(skip_serializing_if = "Option::is_none")]
    estimates: Option<Vec<archive::EnergyEstimate>>,
    remembered: bool,
    rows: Vec<Sample>,
    added: usize,
    id: u64,
    action: String,
    expires: i64,
}
#[derive(Default)]
pub struct State {
    pub seen: Option<Instant>,
    pub battery: Option<u8>,
    pub connected: bool,
    pub control: bool,
    pub settings: bool,
    pub added: usize,
    pub revision: u64,
    pub message: String,
    pub options: BTreeMap<String, bool>,
    pub categories: bool,
    pub live_reading: Option<(i64, u8)>,
    invite_deadline: Option<Instant>,
    client: Option<String>,
    pub remembered: bool,
    next: u64,
    pending: Option<(u64, String, i64)>,
    pub stopped: bool,
}
impl State {
    fn invite_expired(&self, now: Instant) -> bool {
        !self.remembered
            && self.seen.is_none()
            && self.invite_deadline.is_some_and(|end| now >= end)
    }

    pub fn client_started(&self) -> bool {
        self.client.is_some()
    }
    pub fn online(&self) -> bool {
        self.seen.is_some_and(|t| t.elapsed().as_secs() < 12)
    }
    pub fn ready(&self) -> bool {
        !self.stopped && self.online() && self.control && self.connected
    }
    pub fn queue(&mut self, action: &str) -> bool {
        if (action.starts_with("set:") && !self.settings)
            || !self.ready()
            || (action.starts_with("sync:") && !self.categories)
            || self.pending.is_some()
        {
            return false;
        }
        self.live_reading = None;
        self.next += 1;
        self.pending = Some((
            self.next,
            action.into(),
            chrono::Utc::now().timestamp() + 90,
        ));
        self.message = match action {
            "pulse" => tr!("Measuring heart rate…", "Nabız ölçülüyor…"),
            "stress" => tr!("Measuring stress…", "Stres ölçülüyor…"),
            _ => tr!("Waiting for iPhone…", "iPhone bekleniyor…"),
        }
        .into();
        true
    }
    pub fn cancel(&mut self) {
        self.pending = None;
        self.message = tr!("Cancelled", "İptal edildi").into();
    }
    // The foreground phone may briefly stop polling while the band is measuring.
    // Keep the existing request alive to its original deadline, without issuing a second one.
    pub fn measuring(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(_, action, _)| matches!(action.as_str(), "pulse" | "stress"))
    }
    pub fn waiting(&mut self) -> bool {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.2 <= chrono::Utc::now().timestamp())
        {
            self.message = if self.measuring() {
                tr!(
                    "No result received. Keep Open Band 10 in the foreground and try again.",
                    "Ölçüm sonucu alınamadı. Open Band 10’u ön planda tutup tekrar dene."
                )
            } else {
                tr!("Request expired", "İsteğin süresi doldu")
            }
            .into();
            self.pending = None;
        }
        self.pending.is_some()
    }
    fn handle(&mut self, req: Request, out: &mut Reply) {
        self.added += out.added;
        if out.added > 0 || req.gps.is_some() {
            self.revision += 1;
        }
        if req.background {
            return;
        }
        self.seen = Some(Instant::now());
        self.categories = req.options.is_some();
        self.options = req.options.unwrap_or_default();
        self.battery = req.battery;
        self.connected = req.connected;
        self.control = req.control;
        self.settings = req.control && req.settings;
        if self.waiting()
            && let Some((id, action, expires)) = &self.pending
        {
            if *id == req.done {
                if self.measuring() && req.live_reading == Some(true) {
                    // The completion acknowledgement and archive batch may be separate polls.
                    // Tag 200 is set only on new manual readings by DirectBand.measure.
                    let range = if action == "pulse" { 30..=220 } else { 1..=99 };
                    let sample = req
                        .rows
                        .iter()
                        .filter(|r| {
                            !r.imported
                                && r.kind == *action
                                && r.details.get(&200) == Some(&1)
                                && (req.from..req.to).contains(&r.start)
                                && (*expires - 90..=*expires).contains(&r.start)
                                && range.contains(&r.value)
                        })
                        .max_by_key(|r| r.start);
                    let Some(sample) = sample else {
                        self.message =
                            tr!("Waiting for the saved reading…", "Ölçüm sonucu bekleniyor…")
                                .into();
                        return;
                    };
                    self.live_reading = Some((sample.start, sample.value as u8));
                    self.message = if action == "pulse" {
                        tr_format!("Heart rate · {} bpm", "Nabız · {} bpm", sample.value)
                    } else {
                        tr_format!("Estimated stress · {}", "Tahmini stres · {}", sample.value)
                    };
                } else {
                    self.message = req.message.chars().take(180).collect();
                }
                self.pending = None;
            } else if !self.connected
                || !self.control
                || (action.starts_with("set:") && !self.settings)
            {
                self.cancel();
            } else {
                out.id = *id;
                out.action = action.clone();
                out.expires = *expires;
            }
        }
    }
}
const PORT: u16 = 53317;
const BONJOUR_TYPE: &str = "_openband10._tcp";

fn route_id(key: &[u8]) -> String {
    hex::encode(&openssl::sha::sha256(key)[..16])
}

fn current_lan_ip() -> Result<Ipv4Addr> {
    let output = std::process::Command::new("ip")
        .args(["-4", "route", "show", "default"])
        .output()?;
    let line = String::from_utf8(output.stdout)?;
    line.lines()
        .filter_map(|l| {
            l.split_once(" src ")?
                .1
                .split_whitespace()
                .next()?
                .parse::<Ipv4Addr>()
                .ok()
        })
        .find(|ip| ip.is_private())
        .context("LAN IPv4")
}

fn probe_relay(ip: Ipv4Addr) -> bool {
    let timeout = Duration::from_millis(400);
    let Ok(mut probe) = TcpStream::connect_timeout(&(ip, PORT).into(), timeout) else {
        return false;
    };
    let _ = probe.set_read_timeout(Some(timeout));
    let _ = probe.set_write_timeout(Some(timeout));
    if probe.write_all(b"BR2?\n").is_err() {
        return false;
    }
    let mut reply = [0; 5];
    probe.read_exact(&mut reply).is_ok() && &reply == b"BR2!\n"
}

fn is_discovery_peer(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v) if v.is_private() || (cfg!(test) && v.is_loopback()))
}

fn bind_discovery(port: u16) -> Option<UdpSocket> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).ok()?;
    socket.set_nonblocking(true).ok()?;
    Some(socket)
}

fn answer_discovery(socket: &UdpSocket, route: &str) {
    let probe = format!("BR2? {route}\n");
    let reply = format!("BR2! {route}\n");
    let mut buf = [0u8; 64];
    for _ in 0..32 {
        let Ok((len, src)) = socket.recv_from(&mut buf) else {
            break;
        };
        if is_discovery_peer(src.ip()) && &buf[..len] == probe.as_bytes() {
            let _ = socket.send_to(reply.as_bytes(), src);
        }
    }
}

struct BonjourGuard(Option<std::process::Child>);
impl BonjourGuard {
    fn start(route: &str) -> Self {
        if cfg!(test) {
            return Self(None);
        }
        let child = std::process::Command::new("avahi-publish-service")
            .args([
                "--no-fail",
                &format!("br2-{route}"),
                BONJOUR_TYPE,
                &PORT.to_string(),
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
        Self(child)
    }
}
impl Drop for BonjourGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

enum Endpoint {
    Direct(TcpListener),
    Relay(UnixListener),
}
impl Endpoint {
    fn bind(key: &[u8]) -> Result<Self> {
        match TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)) {
            Ok(listener) => {
                listener.set_nonblocking(true)?;
                Ok(Self::Direct(listener))
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                // Only use the Open Band 10 home service if it answers our probe.
                let ip = current_lan_ip()?;
                ensure!(probe_relay(ip), "port busy");
                let address =
                    UnixAddr::from_abstract_name(format!("band-route-v2-{}", route_id(key)))?;
                let listener = UnixListener::bind_addr(&address)?;
                listener.set_nonblocking(true)?;
                Ok(Self::Relay(listener))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn receive(&self, key: &[u8], path: &Path, state: &Mutex<State>) -> Result<()> {
        let timeout = Some(Duration::from_secs(10));
        match self {
            Self::Direct(listener) => {
                let (socket, addr) = listener.accept()?;
                ensure!(matches!(addr.ip(), IpAddr::V4(v) if v.is_private()), "LAN");
                socket.set_read_timeout(timeout)?;
                socket.set_write_timeout(timeout)?;
                serve(socket, key, path, state)
            }
            Self::Relay(listener) => {
                let (socket, _) = listener.accept()?;
                socket.set_read_timeout(timeout)?;
                socket.set_write_timeout(timeout)?;
                serve(socket, key, path, state)
            }
        }
    }
}
fn serve(
    mut socket: impl Read + Write,
    key: &[u8],
    path: &Path,
    state: &Mutex<State>,
) -> Result<()> {
    let mut hello = [0; 37];
    socket.read_exact(&mut hello)?;
    ensure!(
        hello.as_slice() == format!("BR2 {}\n", route_id(key)).as_bytes(),
        "session"
    );
    let mut challenge = [0; 17];
    openssl::rand::rand_bytes(&mut challenge[..16])?;
    socket.write_all(&challenge[..16])?;
    let mut len = [0; 4];
    socket.read_exact(&mut len)?;
    let size = u32::from_be_bytes(len) as usize;
    ensure!((28..=LIMIT).contains(&size), "size");
    let mut frame = vec![0; size];
    socket.read_exact(&mut frame)?;
    let req: Request = serde_json::from_slice(&open(key, &challenge, &frame)?)?;
    {
        let mut session = state.lock().unwrap();
        // A socket accepted before expiry can finish its handshake afterwards.
        ensure!(
            !session.stopped && !session.invite_expired(Instant::now()) && req.client.len() == 36,
            "closed"
        );
        ensure!(
            session.client.get_or_insert_with(|| req.client.clone()) == &req.client,
            "peer"
        );
        if req.close {
            session.cancel();
            session.stopped = true;
            return Ok(());
        }
    }
    let mut out = Reply::default();
    if req.to != 0 {
        let mut db = archive::open(path)?;
        (out.rows, out.added) = exchange(&mut db, req.from, req.to, &req.rows)?;
        out.estimates = Some(archive::estimates(&db)?);
    }
    if let Some(gps) = &req.gps {
        use openssl::base64::decode_block;
        ensure!(gps.len() <= 4000000 && gps.len() % 4 == 0, "route");
        let data = decode_block(gps)?;
        route::receive_batch(&data)?;
    }
    if req.remember && !cfg!(test) {
        let _guard = KEYRING.lock().unwrap();
        let should_save = {
            let s = state.lock().unwrap();
            ensure!(!s.stopped, "closed");
            !s.remembered
        };
        if should_save {
            let value = pairing_value(&req.client, key);
            if crate::secrets::store(ACCOUNT, &value).is_ok() {
                state.lock().unwrap().remembered = true;
            }
        }
    }
    let mut state = state.lock().unwrap();
    out.remembered = state.remembered;
    ensure!(!state.stopped, "closed");
    state.handle(req, &mut out);
    drop(state);
    challenge[16] = 1;
    let bytes = seal(key, &challenge, &serde_json::to_vec(&out)?)?;
    ensure!(bytes.len() <= LIMIT, "size");
    socket.write_all(&(bytes.len() as u32).to_be_bytes())?;
    socket.write_all(&bytes)?;
    Ok(())
}
const ACCOUNT: &str = "iphone-wifi-v1";
static KEYRING: Mutex<()> = Mutex::new(());
fn pairing_value(client: &str, key: &[u8]) -> Zeroizing<String> {
    Zeroizing::new(format!(
        "auto:{client}:{}",
        Zeroizing::new(hex::encode(key)).as_str()
    ))
}
fn parse_pair(value: &str) -> Result<(String, Zeroizing<[u8; 32]>)> {
    let (host, rest) = value.split_once(':').context("address")?;
    let host_ok = host == "auto" || host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private());
    let (client, encoded) = rest.split_once(':').context("client")?;
    ensure!(host_ok && client.len() == 36, "pair");
    let mut key = Zeroizing::new([0; 32]);
    hex::decode_to_slice(encoded, key.as_mut())?;
    Ok((client.to_owned(), key))
}
pub fn forget() -> Result<()> {
    let _guard = KEYRING.lock().unwrap();
    if !cfg!(test) {
        crate::secrets::clear(ACCOUNT)?;
    }
    Ok(())
}

pub struct Session {
    active: bool,
    pub state: Arc<Mutex<State>>,
    pub invite: Zeroizing<String>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.state.lock().unwrap().stopped = true;
        if self.active {
            ACTIVE.store(false, Ordering::Release);
        }
    }
}
impl Session {
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        ACTIVE.store(active, Ordering::Release);
    }
    pub fn restore(path: std::path::PathBuf) -> Result<Option<Self>> {
        let Some(value) = crate::secrets::lookup(ACCOUNT)? else {
            return Ok(None);
        };
        if value.as_str() == "revoked" {
            return Ok(None);
        }
        let (client, key) = parse_pair(&value)?;
        Self::listen(path, None, key, Some(client)).map(Some)
    }
    pub fn start(path: std::path::PathBuf) -> Result<Self> {
        let ip = current_lan_ip()?;
        let mut key = Zeroizing::new([0; 32]);
        openssl::rand::rand_bytes(key.as_mut())?;
        Self::listen(path, Some(ip), key, None)
    }
    fn listen(
        path: std::path::PathBuf,
        invite_ip: Option<Ipv4Addr>,
        key: Zeroizing<[u8; 32]>,
        client: Option<String>,
    ) -> Result<Self> {
        let remembered = client.is_some();
        let mut listener = if remembered {
            None
        } else {
            Some(Endpoint::bind(key.as_ref())?)
        };
        let invite = if remembered {
            Zeroizing::new(String::new())
        } else {
            let ip = invite_ip.context("LAN IPv4")?;
            Zeroizing::new(format!(
                "BR2:{ip}:{PORT}:{}",
                hex::encode(key.as_ref() as &[u8])
            ))
        };
        let state = Arc::new(Mutex::new(State {
            invite_deadline: Some(Instant::now() + Duration::from_secs(180)),
            remembered,
            client,
            next: if remembered {
                chrono::Utc::now().timestamp_millis() as u64
            } else {
                0
            },
            ..Default::default()
        }));
        let shared = state.clone();
        let worker = move || {
            let route = route_id(key.as_ref());
            let _bonjour = BonjourGuard::start(&route);
            let mut discovery = bind_discovery(PORT);
            let mut last_check = Instant::now();
            loop {
                {
                    let session = shared.lock().unwrap();
                    if session.stopped || session.invite_expired(Instant::now()) {
                        break;
                    }
                }
                if listener.is_none() {
                    listener = Endpoint::bind(key.as_ref()).ok();
                }
                let Some(active_listener) = listener.as_ref() else {
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                };
                if discovery.is_none() && last_check.elapsed() >= Duration::from_secs(5) {
                    discovery = bind_discovery(PORT);
                }
                if let Some(udp) = discovery.as_ref() {
                    answer_discovery(udp, &route);
                }
                if matches!(active_listener, Endpoint::Relay(_))
                    && last_check.elapsed() >= Duration::from_secs(5)
                {
                    last_check = Instant::now();
                    if !shared.lock().unwrap().online() && !current_lan_ip().is_ok_and(probe_relay)
                    {
                        listener = None;
                        continue;
                    }
                } else if last_check.elapsed() >= Duration::from_secs(5) {
                    last_check = Instant::now();
                }
                if active_listener
                    .receive(key.as_ref(), &path, &shared)
                    .is_err()
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            shared.lock().unwrap().stopped = true;
        };
        std::thread::Builder::new()
            .name("band-route".into())
            .spawn(worker)?;
        Ok(Self {
            state,
            invite,
            active: false,
        })
    }
}

#[cfg(test)]
impl Session {
    pub fn fixture() -> Self {
        let state = State {
            seen: Some(Instant::now()),
            connected: true,
            control: true,
            settings: true,
            categories: true,
            options: BTreeMap::from([("7/22".into(), true)]),
            ..Default::default()
        };
        Self {
            active: false,
            state: Arc::new(Mutex::new(state)),
            invite: Zeroizing::new(String::new()),
        }
    }
    pub fn action(&self) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .pending
            .as_ref()
            .map(|p| p.1.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: i64 = 1700000000;
    fn sample(kind: &str, value: i64) -> Sample {
        Sample {
            kind: kind.into(),
            start: BASE,
            end: BASE + 60,
            value,
            details: BTreeMap::new(),
            imported: false,
        }
    }
    #[test]
    fn exchange_is_additive_and_preserves_existing_data() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mut db = archive::open(&temp.path().join("db"))?;
        let mut apple = sample("steps", 12).to_record()?;
        apple.source = "Huawei Health".into();
        archive::save_activity(&mut db, &[apple, sample("energy", 2501).to_record()?])?;
        let rows = [
            sample("steps", 25),
            sample("energy", 1000),
            sample("pulse", 79),
        ];
        let (pc, n) = exchange(&mut db, BASE, BASE + 70, &rows)?;
        assert_eq!(n, 2);
        assert_eq!(pc.len(), 1);
        assert_eq!(pc[0].value, 2501);
        let (pc, n) = exchange(&mut db, BASE, BASE + 70, &rows)?;
        assert_eq!(n, 0);
        assert_eq!(pc.len(), 3);
        assert_eq!(archive::record_count(&db)?, 4);
        let mut direct = sample("steps", 26).to_record()?;
        direct.source = "HUAWEI Band 10 (native)".into();
        archive::save_activity(&mut db, &[direct])?;
        let visible = archive::records(&db, BASE, BASE + 70)?;
        assert_eq!(visible.len(), 4);
        assert!(visible.iter().any(|r| r.value == "26"));
        assert_eq!(archive::record_count(&db)?, 5);
        assert!(exchange(&mut db, BASE, BASE + 70, &[sample("bad", 15)]).is_err());
        Ok(())
    }
    #[test]
    fn invitation_deadline_applies_only_to_new_connections() {
        let end = Instant::now();
        let mut state = State {
            invite_deadline: Some(end),
            ..Default::default()
        };
        assert!(!state.invite_expired(end - Duration::from_secs(1)));
        assert!(state.invite_expired(end));
        state.seen = Some(end);
        assert!(!state.invite_expired(end));
        state.seen = None;
        state.remembered = true;
        assert!(!state.invite_expired(end));
    }

    #[test]
    fn rejects_replay_reflection_and_modification() -> Result<()> {
        let key = [42; 32];
        let mut nonce = [0; 17];
        let mut packet = seal(&key, &nonce, b"hello")?;
        assert_eq!(open(&key, &nonce, &packet)?, b"hello");
        nonce[16] = 1;
        assert!(open(&key, &nonce, &packet).is_err());
        nonce[16] = 0;
        nonce[2] = 1;
        assert!(open(&key, &nonce, &packet).is_err());
        nonce[2] = 0;
        packet[12] ^= 1;
        assert!(open(&key, &nonce, &packet).is_err());
        Ok(())
    }
    #[test]
    fn phone_status_does_not_complete_mismatched_or_cancelled_commands() {
        let mut s = State::default();
        let poll = |done| {
            serde_json::from_value(serde_json::json!({
            "client":"test","from":0,"to":0,"rows":[],"connected":true,"control":true,
            "settings":true,"options":{"7/22":false},"done":done,"liveReading":true,"message":"ok"
        })).unwrap()
        };
        let mut reply = Reply::default();
        s.handle(poll(0), &mut reply);
        assert_eq!(s.options.get("7/22"), Some(&false));
        assert!(s.queue("sync:trueSleep"));
        s.handle(poll(0), &mut reply);
        assert_eq!(reply.action, "sync:trueSleep");
        s.cancel();
        assert!(s.queue("pulse"));
        s.handle(poll(1), &mut reply);
        assert_eq!(reply.action, "pulse");
        assert!(s.live_reading.is_none());
        let mut ack = Reply::default();
        s.handle(poll(2), &mut ack);
        assert!(s.waiting() && s.live_reading.is_none() && ack.id == 0);
        s.seen = Some(Instant::now() - Duration::from_secs(14));
        assert!(!s.online() && s.measuring() && s.waiting());
        let mut batch: Request = poll(2);
        let now = chrono::Utc::now().timestamp();
        batch.from = now - 3600;
        batch.to = now + 1;
        let mut row = sample("pulse", 73);
        row.start = now - 200;
        row.details.insert(200, 1);
        batch.rows.push(row.clone());
        row.start = now;
        row.details.clear();
        batch.rows.push(row);
        s.handle(batch, &mut ack);
        assert!(s.waiting() && s.live_reading.is_none());
        let mut batch: Request = poll(2);
        batch.from = now - 3600;
        batch.to = now + 1;
        let mut row = sample("pulse", 74);
        row.start = now;
        row.details.insert(200, 1);
        batch.rows.push(row);
        s.handle(batch, &mut ack);
        assert!(!s.waiting() && s.live_reading == Some((now, 74)));
        assert!(s.message.contains("74 bpm"));
        s.stopped = true;
        assert!(!s.queue("stress"));
    }
    #[test]
    fn background_sync_updates_history_without_taking_bluetooth_or_commands() {
        let req = serde_json::from_value(serde_json::json!({
            "client":"test", "background":true,"from":0,"to":0,"rows":[],
            "connected":true,"control":true,"done":0,"message":""
        }))
        .unwrap();
        let mut state = State::default();
        let mut reply = Reply {
            added: 1,
            ..Default::default()
        };
        state.handle(req, &mut reply);
        assert_eq!(state.revision, 1);
        assert!(!state.online() && !state.ready());
        assert_eq!(reply.id, 0);
    }
    #[test]
    fn saved_pair_accepts_auto_and_legacy_private_endpoints() -> Result<()> {
        let client = "00000000-0000-0000-0000-000000000001";
        let value = pairing_value(client, &[42; 32]);
        assert!(value.starts_with("auto:"));
        let (id, key) = parse_pair(&value)?;
        assert_eq!(id.as_str(), client);
        assert!(*key == [42; 32]);
        let legacy = value.replacen("auto:", "10.0.0.2:", 1);
        let (legacy_id, legacy_key) = parse_pair(&legacy)?;
        assert_eq!(legacy_id.as_str(), client);
        assert!(*legacy_key == [42; 32]);
        assert!(parse_pair("revoked").is_err());
        assert!(parse_pair(&value.replacen("auto:", "8.8.8.8:", 1)).is_err());
        Ok(())
    }
    #[test]
    fn udp_discovery_answers_only_matching_route() -> Result<()> {
        let server = bind_discovery(0).context("bind udp")?;
        let port = server.local_addr()?.port();
        let route = route_id(&[42; 32]);
        let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        client.set_read_timeout(Some(Duration::from_millis(200)))?;
        client.send_to(
            b"BR2? 00000000000000000000000000000000\n",
            (Ipv4Addr::LOCALHOST, port),
        )?;
        answer_discovery(&server, &route);
        let mut buf = [0u8; 64];
        assert!(client.recv_from(&mut buf).is_err());
        client.send_to(
            format!("BR2? {route}\n").as_bytes(),
            (Ipv4Addr::LOCALHOST, port),
        )?;
        answer_discovery(&server, &route);
        let (len, _) = client.recv_from(&mut buf)?;
        assert_eq!(&buf[..len], format!("BR2! {route}\n").as_bytes());
        Ok(())
    }
    #[test]
    fn commands_require_recent_consent_and_expire() {
        let mut s = State {
            connected: true,
            seen: Some(Instant::now()),
            ..Default::default()
        };
        s.queue("pulse");
        assert!(!s.waiting());
        s.control = true;
        s.queue("set:7/22:1");
        assert!(!s.waiting());
        s.queue("pulse");
        s.queue("find");
        assert_eq!(s.pending.as_ref().unwrap().1, "pulse");
        s.pending.as_mut().unwrap().2 = 0;
        assert!(!s.waiting());
        s.seen = None;
        s.queue("pulse");
        assert!(!s.waiting());
    }
    #[test]
    #[ignore = "requires the home IPA service and ios/tests/run.sh; synthetic archive only"]
    fn swift_rust_home_port() -> Result<()> {
        use std::{os::fd::OwnedFd, process::Command};
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.sqlite");
        let mut db = archive::open(&path)?;
        archive::save_activity(&mut db, &[sample("energy", 2501).to_record()?])?;
        let session = Session::start(path)?;
        let ip = session
            .invite
            .split(':')
            .nth(1)
            .context("address")?
            .parse::<Ipv4Addr>()?;
        let exercise = |session: &Session, invite: &str, db: &rusqlite::Connection| -> Result<()> {
            let client = TcpStream::connect((ip, PORT))?;
            client.set_read_timeout(Some(Duration::from_secs(10)))?;
            {
                let mut state = session.state.lock().unwrap();
                state.connected = true;
                state.control = true;
                state.seen = Some(Instant::now());
                state.next = 0;
                state.queue("pulse");
            }
            let status = Command::new("target/ios-protocol-tests/.build/debug/ProtocolTest")
                .arg("--pc-fixture")
                .env("BAND_ROUTE_FIXTURE", invite)
                .stdin(OwnedFd::from(client.try_clone()?))
                .stdout(OwnedFd::from(client))
                .status()?;
            ensure!(status.success(), "Swift exchange failed");
            assert_eq!(session.state.lock().unwrap().battery, Some(98));
            assert_eq!(archive::record_count(db)?, 2);
            Ok(())
        };
        exercise(&session, &session.invite, &db)?;
        let invite = session.invite.clone();
        let id = session
            .state
            .lock()
            .unwrap()
            .client
            .clone()
            .context("client")?;
        let key = hex::decode(invite.rsplit(':').next().context("key")?)?;
        let value = pairing_value(&id, &key);
        drop(session);
        std::thread::sleep(Duration::from_millis(200));
        let (client, key) = parse_pair(&value)?;
        let second = dir.path().join("restart.sqlite");
        let mut db = archive::open(&second)?;
        archive::save_activity(&mut db, &[sample("energy", 2501).to_record()?])?;
        let restored = Session::listen(second, None, key, Some(client))?;
        assert!(restored.invite.is_empty());
        assert!(restored.state.lock().unwrap().next > 1);
        std::thread::sleep(Duration::from_millis(200));
        exercise(&restored, &invite, &db)?;
        Ok(())
    }
    #[test]
    #[ignore = "requires ios/tests/run.sh Swift binary; loopback only"]
    fn swift_rust_loopback() -> Result<()> {
        use std::{os::fd::OwnedFd, process::Command};
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("db");
        let mut db = archive::open(&path)?;
        archive::save_activity(&mut db, &[sample("energy", 2501).to_record()?])?;
        archive::set_preference(
            &db,
            "energy.estimate.v1",
            r#"{"workout":1700000001,"total":8,"energy":{"1700000000":6500}}"#,
        )?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let client = TcpStream::connect(listener.local_addr()?)?;
        let (server, _) = listener.accept()?;
        let mut child = Command::new("target/ios-protocol-tests/.build/debug/ProtocolTest")
            .arg("--pc-fixture")
            .stdin(OwnedFd::from(client.try_clone()?))
            .stdout(OwnedFd::from(client))
            .spawn()?;
        let mut state = State {
            connected: true,
            control: true,
            seen: Some(Instant::now()),
            ..Default::default()
        };
        state.queue("pulse");
        let state = Mutex::new(state);
        let sent = serve(server, &[0x1a; 32], &path, &state);
        let status = child.wait()?;
        sent?;
        ensure!(status.success(), "swift");
        let client = TcpStream::connect(listener.local_addr()?)?;
        let (server, _) = listener.accept()?;
        let mut manual = Command::new("target/ios-protocol-tests/.build/debug/ProtocolTest")
            .args(["--pc-fixture", "--manual"])
            .stdin(OwnedFd::from(client.try_clone()?))
            .stdout(OwnedFd::from(client))
            .spawn()?;
        let sent = serve(server, &[0x1a; 32], &path, &state);
        let status = manual.wait()?;
        sent?;
        ensure!(status.success(), "Swift manual transfer");
        let mut session = state.lock().unwrap();
        assert!(!session.waiting());
        assert_eq!(session.live_reading.map(|p| p.1), Some(81));
        assert_eq!(archive::record_count(&db)?, 3);
        let all = archive::records(&db, BASE, BASE + 1000)?;
        assert_eq!(all.len(), 2);
        assert!(all[0].value.contains("900 m"));
        assert_eq!(Sample::from_record(&all[0]).unwrap().details[&102], 122);
        Ok(())
    }
}
