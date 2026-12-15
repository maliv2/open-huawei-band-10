use anyhow::{Result, ensure};
use rusqlite::Connection;
use std::{os::unix::fs::DirBuilderExt, path::PathBuf};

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

fn store(db: &mut Connection, points: &[Point]) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS points(t INTEGER PRIMARY KEY, lat REAL NOT NULL, lon REAL NOT NULL)")?;
    let tx = db.transaction()?;
    for p in points {
        tx.execute(
            "INSERT OR IGNORE INTO points VALUES(?,?,?)",
            (p.time, p.lat, p.lon),
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn persist(points: Vec<Point>) -> Result<()> {
    let path = path();
    let dir = path.parent().unwrap();
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(dir)?;
    if !path.try_exists()? {
        tempfile::NamedTempFile::new_in(dir)?.persist_noclobber(&path)?;
    }
    store(&mut Connection::open(path)?, &points)
}

fn query(db: &Connection, start: i64, end: i64) -> Result<Vec<Point>> {
    let mut stmt =
        db.prepare("SELECT t,lat,lon FROM points WHERE t BETWEEN ? AND ? ORDER BY t LIMIT 100000")?;
    Ok(stmt
        .query_map((start, end), |r| {
            Ok(Point {
                time: r.get(0)?,
                lat: r.get(1)?,
                lon: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn load(start: i64, end: i64) -> Result<Vec<Point>> {
    if !path().try_exists()? {
        return Ok(vec![]);
    }
    query(&Connection::open(path())?, start, end)
}

pub fn clear() -> Result<()> {
    if path().try_exists()? {
        Connection::open(path())?.execute_batch("PRAGMA secure_delete=ON; DELETE FROM points;")?;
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
}
