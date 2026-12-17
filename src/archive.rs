use crate::fitness::{BAND_TRUSLEEP_KIND, TRUSLEEP_MISSING};
use anyhow::{Context, Result, ensure};
use chrono::DateTime;
use quick_xml::{Reader, events::Event};
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use std::{collections::HashMap, fs::File, io::BufReader, path::Path};

const ARCHIVE_ID: i32 = 0x48424c31;

#[derive(Clone, Serialize)]
pub struct Record {
    pub source: String,
    pub kind: String,
    pub start: i64,
    pub end: i64,
    pub unit: String,
    pub value: String,
}

fn key(connection: &Connection, password: &str) -> Result<()> {
    ensure!(
        !password.is_empty(),
        tr!(
            "Archive password cannot be empty.",
            "Arşiv parolası boş olamaz."
        )
    );
    let version: String = connection.query_row("PRAGMA cipher_version", [], |row| row.get(0))?;
    ensure!(
        !version.is_empty(),
        tr!("Could not load SQLCipher.", "SQLCipher yüklenemedi.")
    );
    connection.pragma_update(None, "key", password)?;
    connection.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    Ok(())
}

pub fn open(path: &Path) -> Result<Connection> {
    if !path.try_exists()? {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let temp = tempfile::NamedTempFile::new_in(parent)?;
        let db = Connection::open(temp.path())?;
        initialize(db)?;
        temp.as_file().sync_all()?;
        match temp.persist_noclobber(path) {
            Ok(_) => File::open(parent)?.sync_all()?,
            Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err.into()),
        }
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    verify(&db, false)?;
    Ok(db)
}

#[cfg(test)]
fn open_encrypted(path: &Path, password: &str) -> Result<Connection> {
    let db = Connection::open(path)?;
    key(&db, password)?;
    initialize(db)
}

fn initialize(db: Connection) -> Result<Connection> {
    let id: i32 = db
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .context(tr!(
            "Could not open archive. Check the file and password.",
            "Arşiv açılamadı. Parolayı ve dosyayı kontrol et."
        ))?;
    if id == 0 {
        db.execute_batch(
            "BEGIN;
            CREATE TABLE records (
                source TEXT NOT NULL, kind TEXT NOT NULL, start INTEGER NOT NULL,
                end INTEGER NOT NULL, unit TEXT NOT NULL, value TEXT NOT NULL,
                PRIMARY KEY(source, kind, start, end, unit, value)
            ) WITHOUT ROWID;
            CREATE INDEX records_by_time ON records(start);
            CREATE TABLE preferences (name TEXT PRIMARY KEY, value TEXT NOT NULL);
            PRAGMA application_id=1212304433;
            PRAGMA user_version=1;
            COMMIT;",
        )?;
    } else {
        ensure!(
            id == ARCHIVE_ID && schema_version(&db)? == 1,
            tr!(
                "Unsupported archive format.",
                "Arşiv biçimi desteklenmiyor."
            )
        );
    }
    Ok(db)
}

fn schema_version(db: &Connection) -> Result<i32> {
    Ok(db.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

// Older databases and encrypted backups may still contain the placeholder.
// Leave the original rows intact, but never expose them as measurements.
pub fn record_count(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT count(*) FROM records WHERE NOT (value=?1 AND kind GLOB ?2)",
        params![
            TRUSLEEP_MISSING.to_string(),
            format!("{BAND_TRUSLEEP_KIND}*")
        ],
        |row| row.get(0),
    )?)
}

// Apply estimates only to display copies. Backups and phone sync use records().
#[derive(serde::Deserialize, Serialize)]
pub struct EnergyEstimate {
    workout: i64,
    total: u32,
    energy: HashMap<i64, u32>,
}

pub fn estimates(db: &Connection) -> Result<Vec<EnergyEstimate>> {
    Ok(preference(db, "energy.estimate.v1")?
        .map(|s| serde_json::from_str(&s))
        .transpose()?
        .into_iter()
        .collect())
}

pub fn display_records(db: &Connection, start: i64, end: i64) -> Result<Vec<Record>> {
    let mut rows = records(db, start, end)?;
    for fix in estimates(db)? {
        for row in &mut rows {
            if !row.source.starts_with("HUAWEI Band 10 (") {
                continue;
            }
            if row.kind == "HKQuantityTypeIdentifierActiveEnergyBurned"
                && row.unit == "kcal"
                && let Some(value) = fix.energy.get(&row.start)
            {
                row.value = format!("{:.3}", f64::from(*value) / 1000.);
                row.source.push_str(" ~");
            } else if row.kind == crate::fitness::BAND_WORKOUT_KIND && row.start == fix.workout {
                row.value = row
                    .value
                    .split(" · ")
                    .map(|part| {
                        if part.ends_with(" kcal") {
                            format!("{} {} kcal", tr!("Estimated", "Tahmini"), fix.total)
                        } else {
                            part.to_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
            }
        }
    }
    Ok(rows)
}

pub fn records(db: &Connection, start: i64, end: i64) -> Result<Vec<Record>> {
    let mut statement = db.prepare(
        "SELECT source, kind, start, end, unit, value FROM records WHERE start < ?2 AND (start >= ?1 OR ((kind = ?3 OR kind GLOB ?4) AND end > ?1)) AND NOT (value=?5 AND kind GLOB ?4) ORDER BY start DESC",
    )?;
    let mut rows = statement
        .query_map(
            params![
                start,
                end,
                crate::fitness::BAND_SLEEP_KIND,
                format!("{BAND_TRUSLEEP_KIND}*"),
                TRUSLEEP_MISSING.to_string(),
            ],
            |r| {
                let mut record = Record {
                    source: r.get(0)?,
                    kind: r.get(1)?,
                    start: r.get(2)?,
                    end: r.get(3)?,
                    unit: r.get(4)?,
                    value: r.get(5)?,
                };
                // Legacy activity packets were divided by 100 and always written
                // with two decimals. New samples (including restored ones) have three.
                if record.kind == "HKQuantityTypeIdentifierActiveEnergyBurned"
                    && record.source.starts_with("HUAWEI Band 10 (")
                    && record.unit == "kcal"
                    && let Some((whole, fraction)) = record.value.split_once('.')
                    && fraction.len() == 2
                    && fraction.bytes().all(|b| b.is_ascii_digit())
                    && let Ok(raw) = format!("{whole}{fraction}").parse::<u16>()
                {
                    record.value = format!("{:.3}", f64::from(raw) / 1000.0);
                }
                Ok(record)
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Native re-sync may later bring a more complete copy. Keep both on disk,
    // but never sum a phone mirror and its native sample twice.
    if rows.iter().any(|r| r.source == crate::companion::SOURCE) {
        let native: std::collections::HashSet<_> = rows
            .iter()
            .filter(|r| {
                r.source != crate::companion::SOURCE && r.source.starts_with("HUAWEI Band 10 (")
            })
            .map(|r| (r.kind.clone(), crate::companion::sample_time(r)))
            .collect();
        rows.retain(|r| {
            r.source != crate::companion::SOURCE
                || !native.contains(&(r.kind.clone(), crate::companion::sample_time(r)))
        });
    }
    Ok(rows)
}

pub fn apple_xml(db: &mut Connection, path: &Path) -> Result<usize> {
    let mut xml = Reader::from_reader(BufReader::new(File::open(path)?));
    let mut buf = Vec::new();
    let mut root_seen = false;
    let mut root_closed = false;
    let tx = db.transaction()?;
    let mut inserted = 0;
    let mut statement = tx.prepare("INSERT OR IGNORE INTO records VALUES (?1,?2,?3,?4,?5,?6)")?;
    loop {
        match xml.read_event_into(&mut buf)? {
            Event::Eof => break,
            Event::Start(tag) if tag.name().as_ref() == "HealthData" => {
                ensure!(
                    !root_seen,
                    tr!(
                        "Multiple Apple Health root elements found.",
                        "Birden fazla Apple Sağlık kökü bulundu."
                    )
                );
                root_seen = true;
            }
            Event::End(tag) if tag.name().as_ref() == "HealthData" => root_closed = true,
            Event::Start(tag) | Event::Empty(tag)
                if root_seen
                    && !root_closed
                    && matches!(tag.name().as_ref(), "Record" | "Workout") =>
            {
                let attrs = tag
                    .attributes()
                    .map(|attr| {
                        let attr = attr?;
                        Ok((
                            attr.key.as_ref().to_owned(),
                            attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)?
                                .into_owned(),
                        ))
                    })
                    .collect::<Result<HashMap<_, _>>>()?;
                let get = |name: &str| attrs.get(name).map(String::as_str).unwrap_or("");
                let source = get("sourceName");
                let device = get("device");
                if source.to_lowercase().contains("huawei")
                    || device.to_lowercase().contains("huawei")
                {
                    let start = DateTime::parse_from_str(get("startDate"), "%Y-%m-%d %H:%M:%S %z")?
                        .timestamp();
                    let end = DateTime::parse_from_str(get("endDate"), "%Y-%m-%d %H:%M:%S %z")?
                        .timestamp();
                    ensure!(
                        end >= start,
                        tr!(
                            "Invalid date range in a record.",
                            "Bir kayıt geçersiz tarih aralığı içeriyor."
                        )
                    );
                    let (kind, value, unit) = if tag.name().as_ref() == "Workout" {
                        (
                            get("workoutActivityType"),
                            get("duration"),
                            get("durationUnit"),
                        )
                    } else {
                        (get("type"), get("value"), get("unit"))
                    };
                    ensure!(
                        !kind.is_empty(),
                        tr!("Missing record type.", "Kayıt türü eksik.")
                    );
                    inserted +=
                        statement.execute(params![source, kind, start, end, unit, value])?;
                }
            }
            _ => {}
        }
        buf.clear();
    }
    ensure!(
        root_seen && root_closed,
        tr!(
            "The Apple Health export.xml file is incomplete or invalid.",
            "Apple Sağlık export.xml dosyası eksik veya geçersiz."
        )
    );
    drop(statement);
    tx.commit()?;
    Ok(inserted)
}

pub fn migrate_local(legacy: &Path, destination: &Path, password: &str) -> Result<()> {
    if destination.try_exists()? {
        open(destination)?;
        return Ok(());
    }
    let mut source = Connection::open_with_flags(legacy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    key(&source, password)?;
    verify(&source, true).context(tr!(
        "Could not open the legacy encrypted archive.",
        "Eski şifreli arşiv açılamadı."
    ))?;
    let parent = destination.parent().context(tr!(
        "Archive folder not found.",
        "Arşiv klasörü bulunamadı."
    ))?;
    let temp = tempfile::NamedTempFile::new_in(parent)?;
    let mut local = initialize(Connection::open(temp.path())?)?;
    let read = source.transaction()?;
    let write = local.transaction()?;
    {
        let mut source_records =
            read.prepare("SELECT source, kind, start, end, unit, value FROM records")?;
        let mut records = source_records.query([])?;
        let mut insert = write.prepare("INSERT INTO records VALUES (?1,?2,?3,?4,?5,?6)")?;
        while let Some(row) = records.next()? {
            insert.execute(params![
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?
            ])?;
        }
        let mut source_preferences = read.prepare("SELECT name, value FROM preferences")?;
        let mut preferences = source_preferences.query([])?;
        let mut insert = write.prepare("INSERT INTO preferences VALUES (?1,?2)")?;
        while let Some(row) = preferences.next()? {
            insert.execute(params![row.get::<_, String>(0)?, row.get::<_, String>(1)?])?;
        }
    }
    write.commit()?;
    read.commit()?;
    verify(&local, true)?;
    drop(local);
    temp.as_file().sync_all()?;
    temp.persist_noclobber(destination)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

fn verify(db: &Connection, integrity_check: bool) -> Result<()> {
    let id: i32 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
    ensure!(
        id == ARCHIVE_ID && schema_version(db)? == 1,
        tr!(
            "Unsupported archive format.",
            "Arşiv biçimi desteklenmiyor."
        )
    );
    if integrity_check {
        let integrity: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        ensure!(
            integrity == "ok",
            tr!(
                "Archive integrity check failed.",
                "Arşiv bütünlük denetiminden geçmedi."
            )
        );
    }
    Ok(())
}

pub fn backup(db: &Connection, destination: &Path, password: &str) -> Result<()> {
    backup_with_settings(db, destination, password, None)
}

pub fn backup_with_settings(
    db: &Connection,
    destination: &Path,
    password: &str,
    settings: Option<&str>,
) -> Result<()> {
    ensure!(
        password.chars().count() >= 12,
        tr!(
            "Use at least 12 characters for the backup password.",
            "Yedek parolası en az 12 karakter olmalı."
        )
    );
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temp = tempfile::NamedTempFile::new_in(parent)?;
    let path = temp.path().to_str().context(tr!(
        "The backup path must be valid UTF-8.",
        "Yedek yolu UTF-8 olmalı."
    ))?;
    db.execute(
        "ATTACH DATABASE ?1 AS portable KEY ?2",
        params![path, password],
    )?;
    let saved: Result<()> = (|| {
        db.query_row("SELECT sqlcipher_export('portable')", [], |_| Ok(()))?;
        db.execute_batch(
            "PRAGMA portable.application_id=1212304433; PRAGMA portable.user_version=1;",
        )?;
        // Filesystem-specific preferences are local to the current installation.
        db.execute("DELETE FROM portable.preferences", [])?;
        if let Some(json) = settings {
            db.execute(
                "INSERT INTO portable.preferences VALUES ('band.settings.v1', ?1)",
                [json],
            )?;
        }
        Ok(())
    })();
    let detached = db.execute_batch("DETACH DATABASE portable");
    saved?;
    detached?;
    let readback = open_backup(temp.path(), password)?;
    ensure!(
        preference(&readback, "band.settings.v1")?.as_deref() == settings,
        tr!("Backup verification failed.", "Yedek doğrulanamadı.")
    );
    drop(readback);
    temp.as_file().sync_all()?;
    temp.persist_noclobber(destination)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

pub fn open_backup(path: &Path, password: &str) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    key(&db, password)?;
    verify(&db, true).context(tr!(
        "Could not verify encrypted backup.",
        "Şifreli yedek doğrulanamadı."
    ))?;
    Ok(db)
}

pub fn restore(db: &mut Connection, source: &Path, password: &str) -> Result<usize> {
    let backup = open_backup(source, password)?;
    let rows = records(&backup, i64::MIN, i64::MAX)?;
    let tx = db.transaction()?;
    let mut added = 0;
    let missing = TRUSLEEP_MISSING.to_string();
    let sleep_pattern = format!("{BAND_TRUSLEEP_KIND}*");
    for row in rows {
        // A device sample may have been corrected since this backup was made.
        if row.source.starts_with("HUAWEI Band 10 (") && tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM records WHERE source=?1 AND kind=?2 AND start=?3 AND end=?4 AND unit=?5 AND NOT (value=?6 AND kind GLOB ?7))",
            params![row.source, row.kind, row.start, row.end, row.unit, missing, sleep_pattern],
            |r| r.get::<_, bool>(0),
        )? {
            continue;
        }
        added += tx.execute(
            "INSERT OR IGNORE INTO records VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                row.source, row.kind, row.start, row.end, row.unit, row.value
            ],
        )?;
    }
    tx.commit()?;
    Ok(added)
}

pub fn export(db: &Connection, path: &Path, json: bool) -> Result<()> {
    let rows = records(db, i64::MIN, i64::MAX)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    if json {
        serde_json::to_writer_pretty(temp.as_file_mut(), &rows)?;
    } else {
        let mut out = csv::WriterBuilder::new()
            .has_headers(false)
            .from_writer(temp.as_file_mut());
        out.write_record([
            "source",
            "kind",
            "start_utc_unix",
            "end_utc_unix",
            "unit",
            "value",
        ])?;
        for mut row in rows {
            for field in [
                &mut row.source,
                &mut row.kind,
                &mut row.unit,
                &mut row.value,
            ] {
                if field.trim_start().starts_with(['=', '+', '-', '@'])
                    && field.parse::<f64>().is_err()
                    || field.starts_with(['\t', '\r', '\n'])
                {
                    field.insert(0, '\'');
                }
            }
            out.serialize(row)?;
        }
        out.flush()?;
    }
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)?;
    Ok(())
}

pub fn preference(db: &Connection, name: &str) -> Result<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(db
        .query_row("SELECT value FROM preferences WHERE name=?1", [name], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_preference(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO preferences VALUES (?1,?2)",
        [name, value],
    )?;
    Ok(())
}

pub fn automatic_backup(db: &Connection, password: &str) -> Result<bool> {
    let Some(folder) = preference(db, "backup_folder")? else {
        return Ok(false);
    };
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let count = record_count(db)?;
    if count == 0
        || preference(db, "last_backup_day")?.as_deref() == Some(&today)
        || preference(db, "last_backup_count")?.as_deref() == Some(&count.to_string())
    {
        return Ok(false);
    }
    let filename = format!(
        "band10-{}.bandvault",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%.3f")
    );
    backup(db, &Path::new(&folder).join(filename), password)?;
    set_preference(db, "last_backup_count", &count.to_string())?;
    set_preference(db, "last_backup_day", &today)?;
    Ok(true)
}

pub fn save_activity(db: &mut Connection, records: &[Record]) -> Result<usize> {
    let tx = db.transaction()?;
    let mut changes = 0;
    for record in records {
        if record.kind.starts_with(BAND_TRUSLEEP_KIND)
            && record.value.parse() == Ok(TRUSLEEP_MISSING)
        {
            continue;
        }
        tx.execute(
            "DELETE FROM records WHERE source=?1 AND kind=?2 AND start=?3 AND end=?4 AND unit=?5 AND value<>?6",
            params![record.source, record.kind, record.start, record.end, record.unit, record.value],
        )?;
        changes += tx.execute(
            "INSERT OR IGNORE INTO records VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                record.source,
                record.kind,
                record.start,
                record.end,
                record.unit,
                record.value
            ],
        )?;
    }
    // A corrected value changes the archive even if the row count is unchanged.
    if changes > 0 {
        tx.execute("DELETE FROM preferences WHERE name='last_backup_count'", [])?;
    }
    tx.commit()?;
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_are_reversible_display_only() -> Result<()> {
        let db = initialize(Connection::open_in_memory()?)?;
        db.execute_batch("INSERT INTO records VALUES
          ('HUAWEI Band 10 (test)','HuaweiBandWorkout',100,170,'summary','Run · 45 kcal · 100 m'),
          ('HUAWEI Band 10 (test)','HKQuantityTypeIdentifierActiveEnergyBurned',120,180,'kcal','34.000'),
          ('Apple','HKQuantityTypeIdentifierActiveEnergyBurned',120,180,'kcal','9.000');")?;
        set_preference(
            &db,
            "energy.estimate.v1",
            r#"{"workout":100,"total":8,"energy":{"120":6500}}"#,
        )?;
        let shown = display_records(&db, 0, 200)?;
        assert!(shown.iter().any(|r| r.value == "6.500"));
        assert!(shown.iter().any(|r| r.value == "9.000"));
        assert!(shown.iter().any(|r| r.value.contains("8 kcal · 100 m")));
        assert!(records(&db, 0, 200)?.iter().any(|r| r.value == "34.000"));
        db.execute("DELETE FROM preferences", [])?;
        assert!(
            display_records(&db, 0, 200)?
                .iter()
                .any(|r| r.value.contains("45 kcal"))
        );
        Ok(())
    }

    #[test]
    fn legacy_band_energy_is_corrected_once_across_restore_and_resync() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = open(&dir.path().join("original"))?;
        let mut sample = Record {
            source: "HUAWEI Band 10 (Test)".into(),
            kind: "HKQuantityTypeIdentifierActiveEnergyBurned".into(),
            start: 0,
            end: 60,
            unit: "kcal".into(),
            value: "42.50".into(),
        };
        let mut imported = sample.clone();
        imported.source = "Apple".into();
        save_activity(&mut db, &[sample.clone(), imported])?;
        let path = dir.path().join("backup");
        let password = "test-password-only";
        backup(&db, &path, password)?;
        let mut restored = open(&dir.path().join("restored"))?;
        assert_eq!(restore(&mut restored, &path, password)?, 2);
        sample.value = "4.250".into();
        assert_eq!(save_activity(&mut restored, &[sample])?, 0);
        let rows = records(&restored, 0, 60)?;
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.value == "4.250"));
        assert!(rows.iter().any(|r| r.value == "42.50"));
        Ok(())
    }

    #[test]
    fn legacy_trusleep_placeholders_are_hidden_without_deleting_records() -> Result<()> {
        use crate::fitness::BAND_TRUSLEEP_HRV_KIND;
        let dir = tempfile::tempdir()?;
        let mut db = open(&dir.path().join("local.sqlite"))?;
        let source = "HUAWEI Band 10 (fixture)";
        for kind in [
            "HuaweiBandTruSleepHrvBaselineMin",
            "HuaweiBandTruSleepHrvBaselineMax",
            BAND_TRUSLEEP_HRV_KIND,
        ] {
            db.execute(
                "INSERT INTO records VALUES (?1,?2,90,120,'ms','4294967295')",
                params![source, kind],
            )?;
        }
        db.execute(
            "INSERT INTO records VALUES (?1,'HuaweiBandTruSleepHrvDayToBaseline',90,120,'raw','6')",
            [source],
        )?;
        db.execute(
            "INSERT INTO records VALUES (?1,?2,90,120,'stage_code','1')",
            params![source, BAND_TRUSLEEP_KIND],
        )?;
        let rows = records(&db, 100, 200)?;
        assert_eq!(rows.len(), 2);
        assert_eq!(record_count(&db)?, 2);
        let day = chrono::DateTime::from_timestamp(90, 0)
            .unwrap()
            .with_timezone(&chrono::Local)
            .date_naive();
        let summary = crate::history::dashboard_summary(&rows, day, None);
        assert_eq!(summary.sleep_averages[1], None);
        assert!(!summary.sleep_details.contains("4294967295"));
        assert!(
            summary
                .sleep_details
                .contains(tr!("6 (raw)", "6 (ham değer)"))
        );
        for json in [false, true] {
            let path = dir.path().join(if json { "out.json" } else { "out.csv" });
            export(&db, &path, json)?;
            assert!(!std::fs::read_to_string(path)?.contains("4294967295"));
        }
        assert_eq!(
            db.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0))?,
            5
        );
        let mut row = Record {
            source: source.into(),
            kind: BAND_TRUSLEEP_HRV_KIND.into(),
            start: 90,
            end: 120,
            unit: "ms".into(),
            value: "48".into(),
        };
        let mut valid = open(&dir.path().join("valid.sqlite"))?;
        save_activity(&mut valid, std::slice::from_ref(&row))?;
        let portable = dir.path().join("valid.bandvault");
        backup(&valid, &portable, "synthetic archive")?;
        assert_eq!(restore(&mut db, &portable, "synthetic archive")?, 1);
        assert_eq!(restore(&mut db, &portable, "synthetic archive")?, 0);
        row.value = u32::MAX.to_string();
        assert_eq!(save_activity(&mut db, &[row])?, 0);
        assert!(records(&db, 100, 200)?.iter().any(|r| r.value == "48"));
        Ok(())
    }

    #[test]
    fn history_includes_sleep_crossing_the_selected_day_boundary() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = open(&dir.path().join("local.sqlite"))?;
        db.execute(
            "INSERT INTO records VALUES ('Band',?1,90,120,'stage_code','6')",
            [crate::fitness::BAND_SLEEP_KIND],
        )?;
        db.execute(
            "INSERT INTO records VALUES ('Band',?1,95,125,'stage_code','2')",
            [crate::fitness::BAND_TRUSLEEP_KIND],
        )?;
        db.execute(
            "INSERT INTO records VALUES ('Band','steps',90,120,'count','40')",
            [],
        )?;
        assert_eq!(records(&db, 100, 200)?.len(), 2);
        assert_eq!(records(&db, 120, 200)?.len(), 1);
        assert!(records(&db, 125, 200)?.is_empty());
        for kind in [
            crate::fitness::BAND_TRUSLEEP_HEART_KIND,
            crate::fitness::BAND_TRUSLEEP_OXYGEN_KIND,
        ] {
            db.execute(
                "INSERT INTO records VALUES ('Band',?1,80,110,'count','90')",
                [kind],
            )?;
        }
        assert_eq!(records(&db, 100, 200)?.len(), 4);
        assert_eq!(records(&db, 110, 200)?.len(), 2);
        Ok(())
    }

    #[test]
    fn migrates_legacy_encrypted_archive_and_keeps_the_original() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir()?;
        let legacy = dir.path().join("archive.sqlite");
        let plain = dir.path().join("health.sqlite");
        let db = open_encrypted(&legacy, "legacy password")?;
        db.execute(
            "INSERT INTO records VALUES ('Band','steps',1,2,'count','40')",
            [],
        )?;
        set_preference(&db, "backup_folder", "/my-backups")?;
        drop(db);
        let original = std::fs::read(&legacy)?;
        assert!(!original.starts_with(b"SQLite format 3"));
        assert!(migrate_local(&legacy, &plain, "wrong password").is_err());
        assert!(!plain.exists());
        migrate_local(&legacy, &plain, "legacy password")?;
        assert!(std::fs::read(&plain)?.starts_with(b"SQLite format 3"));
        assert_eq!(
            std::fs::metadata(&plain)?.permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(std::fs::read(&legacy)?, original);
        let db = open(&plain)?;
        assert_eq!(records(&db, 0, 100)?.len(), 1);
        assert_eq!(
            preference(&db, "backup_folder")?.as_deref(),
            Some("/my-backups")
        );
        migrate_local(&legacy, &plain, "no longer needed")?;
        assert_eq!(records(&db, 0, 100)?.len(), 1);
        Ok(())
    }

    #[test]
    fn activity_updates_same_measurement_without_duplicates() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = open(&dir.path().join("archive.sqlite"))?;
        let mut row = Record {
            source: "HUAWEI Band 10 (test)".into(),
            kind: "steps".into(),
            start: 300,
            end: 360,
            unit: "count".into(),
            value: "20".into(),
        };
        assert_eq!(save_activity(&mut db, std::slice::from_ref(&row))?, 1);
        assert_eq!(save_activity(&mut db, std::slice::from_ref(&row))?, 0);
        row.value = "22".into();
        assert_eq!(save_activity(&mut db, std::slice::from_ref(&row))?, 1);
        let stored = records(&db, 0, 500)?;
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].value, "22");
        Ok(())
    }

    #[test]
    fn corrected_sample_is_backed_up_and_survives_restoring_an_older_copy() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = open(&dir.path().join("health.sqlite"))?;
        let mut row = Record {
            source: "HUAWEI Band 10 (test)".into(),
            kind: "steps".into(),
            start: 100,
            end: 160,
            unit: "count".into(),
            value: "12".into(),
        };
        let password = "test backup password";
        set_preference(&db, "backup_folder", dir.path().to_str().unwrap())?;
        save_activity(&mut db, std::slice::from_ref(&row))?;
        assert!(automatic_backup(&db, password)?);
        let old = std::fs::read_dir(dir.path())?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|ext| ext == "bandvault"))
            .unwrap();
        set_preference(&db, "last_backup_day", "yesterday")?;
        save_activity(&mut db, std::slice::from_ref(&row))?;
        assert!(!automatic_backup(&db, password)?);
        row.value = "15".into();
        save_activity(&mut db, &[row])?;
        assert!(automatic_backup(&db, password)?);
        assert_eq!(restore(&mut db, &old, password)?, 0);
        let rows = records(&db, 0, 200)?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].value, "15");
        Ok(())
    }

    #[test]
    fn encrypted_backup_round_trip_and_duplicate_import() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let xml = dir.path().join("export.xml");
        std::fs::write(
            &xml,
            r#"<?xml version="1.0"?><HealthData>
            <Record type="HKQuantityTypeIdentifierStepCount" sourceName="HUAWEI Health" unit="count" value="500"
            startDate="2026-12-12 09:00:00 +0300" endDate="2026-12-12 09:30:00 +0300"/>
            <Record type="HKQuantityTypeIdentifierStepCount" sourceName="iPhone" unit="count" value="70"
            startDate="2026-12-12 09:00:00 +0300" endDate="2026-12-12 09:30:00 +0300"/>
            </HealthData>"#,
        )?;
        let path = dir.path().join("local.sqlite");
        let mut db = open(&path)?;
        assert_eq!(apple_xml(&mut db, &xml)?, 1);
        assert_eq!(apple_xml(&mut db, &xml)?, 0);
        assert!(std::fs::read(&path)?.starts_with(b"SQLite format 3"));
        set_preference(&db, "backup_folder", "/private/location")?;
        let portable = dir.path().join("test.bandvault");
        backup(&db, &portable, "separate backup password")?;
        assert!(backup(&db, &portable, "separate backup password").is_err());
        let mut restored = open(&dir.path().join("restored.sqlite"))?;
        assert!(restore(&mut restored, &portable, "a wrong password").is_err());
        assert_eq!(
            restore(&mut restored, &portable, "separate backup password")?,
            1
        );
        assert_eq!(
            restore(&mut restored, &portable, "separate backup password")?,
            0
        );
        let saved = open_backup(&portable, "separate backup password")?;
        assert!(preference(&saved, "backup_folder")?.is_none());
        assert!(restore(&mut restored, &xml, "separate backup password").is_err());
        assert_eq!(records(&restored, 0, i64::MAX)?.len(), 1);

        let auto_dir = dir.path().join("automated");
        std::fs::create_dir(&auto_dir)?;
        set_preference(&restored, "backup_folder", auto_dir.to_str().unwrap())?;
        assert!(automatic_backup(&restored, "separate backup password")?);
        assert!(!automatic_backup(&restored, "separate backup password")?);
        assert_eq!(std::fs::read_dir(&auto_dir)?.count(), 1);
        Ok(())
    }

    #[test]
    fn incomplete_xml_rolls_back() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let xml = dir.path().join("export.xml");
        std::fs::write(
            &xml,
            r#"<HealthData><Record type="steps" sourceName="Huawei" value="5"
            startDate="2026-12-12 09:00:00 +0300" endDate="2026-12-12 09:30:00 +0300"/>"#,
        )?;
        let mut db = open(&dir.path().join("local.sqlite"))?;
        assert!(apple_xml(&mut db, &xml).is_err());
        assert!(records(&db, 0, i64::MAX)?.is_empty());
        Ok(())
    }
}
