use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    process::{Command, Stdio},
};
use zeroize::Zeroizing;

const SERVICE: &str = "dev.huawei_band_linux.App";

pub fn lookup(account: &str) -> Result<Option<Zeroizing<String>>> {
    let out = Command::new("secret-tool")
        .args(["lookup", "application", SERVICE, "purpose", account])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .context(tr!(
            "Could not reach the system keyring.",
            "Sistem anahtarlığına ulaşılamadı."
        ))?;
    if !out.status.success() {
        return Ok(None);
    }
    let mut value = Zeroizing::new(String::from_utf8(out.stdout)?);
    if value.ends_with('\n') {
        value.pop();
    }
    Ok(Some(value))
}

pub fn store(account: &str, password: &str) -> Result<()> {
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=Huawei Band Linux",
            "application",
            SERVICE,
            "purpose",
            account,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .context(tr!("Could not open keyring.", "Anahtarlık açılamadı."))?
        .write_all(password.as_bytes())?;
    ensure!(
        child.wait()?.success(),
        tr!(
            "Could not save to the system keyring.",
            "Sistem anahtarlığına kaydedilemedi."
        )
    );
    Ok(())
}

pub fn clear(account: &str) -> Result<()> {
    let status = Command::new("secret-tool")
        .args(["clear", "application", SERVICE, "purpose", account])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context(tr!(
            "Could not reach the system keyring.",
            "Sistem anahtarlığına ulaşılamadı."
        ))?;
    if !status.success() && lookup(account)?.is_some() {
        anyhow::bail!(tr!(
            "Could not remove the item from the system keyring.",
            "Kayıt sistem anahtarlığından silinemedi."
        ));
    }
    Ok(())
}

pub fn verify_writable() -> Result<()> {
    let mut probe = Zeroizing::new([0u8; 16]);
    openssl::rand::rand_bytes(probe.as_mut())?;
    let value = Zeroizing::new(hex::encode(*probe));
    store("keyring-write-check", &value)?;
    let _ = clear("keyring-write-check");
    Ok(())
}
