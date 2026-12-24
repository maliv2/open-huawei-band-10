use anyhow::{Result, ensure};
use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
};

const ROUTE_BLOB_VERSION: u8 = 1;
const MAX_DECOMPRESSED_DAY_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub time: i64,
    pub lat: f64,
    pub lon: f64,
}

fn path() -> PathBuf {
    gtk::glib::user_data_dir().join("huawei-band-linux/routes.sqlite")
}

// 12-byte little-endian samples, seconds since Unix epoch and signed E7 coordinates.
fn decode_with_limit(bytes: &[u8], now: i64, limit: usize) -> Result<Vec<Point>> {
    ensure!(
        !bytes.is_empty() && bytes.len().is_multiple_of(12) && bytes.len() <= limit,
        "GPS"
    );
    bytes
        .as_chunks::<12>()
        .0
        .iter()
        .map(|p| {
            let time = u32::from_le_bytes(p[..4].try_into()?) as i64;
            let lat = i32::from_le_bytes(p[4..8].try_into()?) as f64 / 1e7;
            let lon = i32::from_le_bytes(p[8..].try_into()?) as f64 / 1e7;
            ensure!(
                (1577836800..=now + 300).contains(&time) && lat.abs() <= 90. && lon.abs() <= 180.,
                "GPS"
            );
            Ok(Point { time, lat, lon })
        })
        .collect()
}

#[cfg(test)]
fn decode(bytes: &[u8], now: i64) -> Result<Vec<Point>> {
    decode_with_limit(bytes, now, 504)
}
pub fn receive_batch(bytes: &[u8]) -> Result<()> {
    persist(decode_with_limit(
        bytes,
        chrono::Utc::now().timestamp(),
        3_000_000,
    )?)
}

fn push_varint(out: &mut Vec<u8>, value: i64) {
    let mut u = ((value << 1) ^ (value >> 63)) as u64;
    loop {
        let byte = (u & 0x7f) as u8;
        u >>= 7;
        if u != 0 {
            out.push(byte | 0x80);
        } else {
            out.push(byte);
            break;
        }
    }
}

fn read_varint(data: &[u8], pos: &mut usize) -> Result<i64> {
    let mut u = 0u64;
    let mut shift = 0u32;
    loop {
        ensure!(*pos < data.len() && shift < 64, "GPS");
        let byte = data[*pos];
        *pos += 1;
        u |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    Ok(((u >> 1) as i64) ^ (-((u & 1) as i64)))
}

fn encode_day(points: &[Point]) -> Result<Vec<u8>> {
    let mut raw = Vec::with_capacity(1 + points.len() * 6);
    raw.push(ROUTE_BLOB_VERSION);
    let (mut prev_t, mut prev_lat, mut prev_lon) = (0i64, 0i64, 0i64);
    for p in points {
        let lat_e7 = (p.lat * 1e7).round() as i64;
        let lon_e7 = (p.lon * 1e7).round() as i64;
        push_varint(&mut raw, p.time - prev_t);
        push_varint(&mut raw, lat_e7 - prev_lat);
        push_varint(&mut raw, lon_e7 - prev_lon);
        prev_t = p.time;
        prev_lat = lat_e7;
        prev_lon = lon_e7;
    }
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw)?;
    Ok(encoder.finish()?)
}

fn decode_day(blob: &[u8]) -> Result<Vec<Point>> {
    let mut raw = Vec::new();
    DeflateDecoder::new(blob)
        .take(MAX_DECOMPRESSED_DAY_BYTES + 1)
        .read_to_end(&mut raw)?;
    ensure!(
        !raw.is_empty()
            && raw.len() as u64 <= MAX_DECOMPRESSED_DAY_BYTES
            && raw[0] == ROUTE_BLOB_VERSION,
        "GPS"
    );
    let mut pos = 1usize;
    let mut points = Vec::new();
    let (mut t, mut lat_e7, mut lon_e7) = (0i64, 0i64, 0i64);
    while pos < raw.len() {
        t += read_varint(&raw, &mut pos)?;
        lat_e7 += read_varint(&raw, &mut pos)?;
        lon_e7 += read_varint(&raw, &mut pos)?;
        points.push(Point {
            time: t,
            lat: lat_e7 as f64 / 1e7,
            lon: lon_e7 as f64 / 1e7,
        });
    }
    Ok(points)
}

fn ensure_schema(db: &mut Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS route_days(day INTEGER PRIMARY KEY, data BLOB NOT NULL);",
    )?;
    let has_legacy: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='points')",
        [],
        |r| r.get(0),
    )?;
    if has_legacy {
        let legacy_points: Vec<Point> = {
            let mut stmt = db.prepare("SELECT t, lat, lon FROM points ORDER BY t")?;
            stmt.query_map([], |r| {
                Ok(Point {
                    time: r.get(0)?,
                    lat: r.get(1)?,
                    lon: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?
        };
        if !legacy_points.is_empty() {
            store_days(db, &legacy_points)?;
        }
        db.execute_batch("DROP TABLE points; PRAGMA auto_vacuum=INCREMENTAL; VACUUM;")?;
    }
    Ok(())
}

fn store_days(db: &mut Connection, points: &[Point]) -> Result<()> {
    let mut by_day = BTreeMap::<i64, Vec<Point>>::new();
    for &p in points {
        by_day.entry(p.time.div_euclid(86400)).or_default().push(p);
    }
    let tx = db.transaction()?;
    for (day, incoming) in by_day {
        let mut merged = BTreeMap::<i64, Point>::new();
        if let Some(existing) = tx
            .query_row("SELECT data FROM route_days WHERE day=?1", [day], |r| {
                r.get::<_, Vec<u8>>(0)
            })
            .optional()?
        {
            for p in decode_day(&existing)? {
                merged.insert(p.time, p);
            }
        }
        let before = merged.len();
        for p in incoming {
            merged.entry(p.time).or_insert(p);
        }
        if merged.len() != before || before == 0 {
            let ordered: Vec<Point> = merged.into_values().collect();
            let blob = encode_day(&ordered)?;
            tx.execute(
                "INSERT OR REPLACE INTO route_days(day, data) VALUES (?1, ?2)",
                (day, blob),
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn store(db: &mut Connection, points: &[Point]) -> Result<()> {
    ensure_schema(db)?;
    if points.is_empty() {
        return Ok(());
    }
    store_days(db, points)
}

fn persist(points: Vec<Point>) -> Result<()> {
    let path = path();
    let dir = path.parent().unwrap();
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(dir)?;
    if !path.try_exists()? {
        let temp = tempfile::NamedTempFile::new_in(dir)?;
        Connection::open(temp.path())?
            .execute_batch("PRAGMA auto_vacuum=INCREMENTAL; CREATE TABLE route_days(day INTEGER PRIMARY KEY, data BLOB NOT NULL);")?;
        temp.persist_noclobber(&path)?;
    }
    store(&mut Connection::open(path)?, &points)
}

fn query(db: &Connection, start: i64, end: i64) -> Result<Vec<Point>> {
    if start > end {
        return Ok(vec![]);
    }
    let first_day = start.div_euclid(86400);
    let last_day = end.div_euclid(86400);
    let mut stmt =
        db.prepare("SELECT data FROM route_days WHERE day BETWEEN ?1 AND ?2 ORDER BY day")?;
    let mut out = Vec::new();
    let mut rows = stmt.query((first_day, last_day))?;
    while let Some(row) = rows.next()? {
        let blob: Vec<u8> = row.get(0)?;
        for p in decode_day(&blob)? {
            if p.time >= start && p.time <= end {
                out.push(p);
                if out.len() >= 100_000 {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

pub fn load(start: i64, end: i64) -> Result<Vec<Point>> {
    if !path().try_exists()? {
        return Ok(vec![]);
    }
    let mut db = Connection::open(path())?;
    ensure_schema(&mut db)?;
    query(&db, start, end)
}

pub fn clear() -> Result<()> {
    if path().try_exists()? {
        let mut db = Connection::open(path())?;
        ensure_schema(&mut db)?;
        db.execute_batch("PRAGMA secure_delete=ON; DELETE FROM route_days; VACUUM;")?;
    }
    Ok(())
}

impl Point {
    // Local tangent plane, wrapped across the date line.
    pub fn offset(self, origin: Self) -> (f64, f64) {
        let dx = (self.lon - origin.lon + 180.).rem_euclid(360.) - 180.;
        (
            dx * origin.lat.to_radians().cos() * 111195.,
            (origin.lat - self.lat) * 111195.,
        )
    }
    pub fn step(self, prev: Self) -> Option<f64> {
        let dt = self.time - prev.time;
        let (x, y) = self.offset(prev);
        let d = x.hypot(y);
        ((1..=60).contains(&dt) && d <= dt as f64 * 40.).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gps_validates_and_merges_retransmissions() -> Result<()> {
        let t = 1800000000i32;
        let bytes = [t, 410000000, 290000000].map(i32::to_le_bytes).concat();
        let mut points = decode(&bytes, t.into())?;
        assert_eq!(points[0].lat, 41.);
        assert!(decode(&bytes[..11], t.into()).is_err());
        assert!(decode(&bytes, 1600000000).is_err());
        assert!(decode(&[t, 910000000, 0].map(i32::to_le_bytes).concat(), t.into()).is_err());
        let p = points[0];
        points.push(Point {
            time: p.time + 5,
            lat: 41.0001,
            ..p
        });
        let mut db = Connection::open_in_memory()?;
        store(&mut db, &points)?;
        store(&mut db, &points)?;
        assert_eq!(query(&db, p.time, p.time + 6)?, points);
        assert_eq!(query(&db, p.time, p.time + 4)?, [p]);
        assert!((points[1].step(p).unwrap() - 11.12).abs() < 0.1);
        assert!(
            Point {
                time: p.time + 70,
                ..p
            }
            .step(p)
            .is_none()
        );
        assert!(
            Point {
                lon: 31.,
                ..points[1]
            }
            .step(p)
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn migrates_legacy_points_table_and_compresses_routes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("routes.sqlite");
        let mut expected = Vec::new();
        {
            let mut db = Connection::open(&path)?;
            db.execute_batch(
                "CREATE TABLE points(t INTEGER PRIMARY KEY, lat REAL NOT NULL, lon REAL NOT NULL)",
            )?;
            let tx = db.transaction()?;
            for i in 0..1500i64 {
                let p = Point {
                    time: 1_795_000_000 + i * 2,
                    lat: 41.0 + i as f64 * 0.00001,
                    lon: 29.0 + i as f64 * 0.00001,
                };
                tx.execute(
                    "INSERT INTO points VALUES (?1,?2,?3)",
                    (p.time, p.lat, p.lon),
                )?;
                expected.push(p);
            }
            tx.commit()?;
        }
        let legacy_size = std::fs::metadata(&path)?.len();
        let mut db = Connection::open(&path)?;
        ensure_schema(&mut db)?;
        drop(db);
        let compressed_size = std::fs::metadata(&path)?.len();
        assert!(
            compressed_size * 3 < legacy_size,
            "expected compressed routes ({compressed_size} B) to be >3x smaller than legacy ({legacy_size} B)"
        );
        let db = Connection::open(&path)?;
        let loaded = query(&db, 1_795_000_000, 1_795_003_000)?;
        assert_eq!(loaded.len(), expected.len());
        for (a, b) in loaded.iter().zip(expected.iter()) {
            assert_eq!(a.time, b.time);
            assert!((a.lat - b.lat).abs() < 1e-7);
            assert!((a.lon - b.lon).abs() < 1e-7);
        }
        Ok(())
    }
}
