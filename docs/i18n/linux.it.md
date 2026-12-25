# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · **Italiano** · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Panoramica](README.it.md)

## Per iniziare

Ti servono una Huawei Band 10 e un PC Linux con Bluetooth LE. Questo progetto indipendente non è affiliato a Huawei.

1. **Installa l’app.** Scarica il pacchetto Ubuntu 24.04 (`.deb`) o l’archivio Linux x86_64 (`.tar.gz`) da [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest), quindi installa il `.deb` oppure estrai ed esegui `huawei-band-linux`.
2. **Abbina su Linux.** Apri le impostazioni Bluetooth e abbina Band 10 con il portachiavi di sistema sbloccato.
3. **Conferma dal polso.** Nell’app scegli **Band → Abbina tramite HiChain**, inserisci altezza, peso, data di nascita e sesso e accetta sulla band. La chiave viene salvata per la riconnessione automatica.
4. **Seleziona Sincronizza tutto** in **Oggi**. In **Impostazioni** puoi pianificare la sincronizzazione (15/30/60 min), cambiare tema o scegliere una delle 12 lingue senza modificare la lingua della band.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Schermata Oggi con totali giornalieri e timeline del sonno">
  <br><em>Schermata Oggi in tema scuro con timeline del sonno e totali (dati di esempio).</em>
</p>

## Uso quotidiano

- **Misurazioni live:** Seleziona **Frequenza cardiaca** o **Stress** in **Oggi** (resta fermo circa 40 s per lo stress).
- **Sonno e tendenze:** Passa il cursore su **Fasi del sonno** o usa le frecce; confronta i giorni in **Salute → Sonno totale** e copia il riepilogo negli appunti.
- **Allenamenti:** Apri **Allenamenti** per visualizzare grafici di battito, SpO₂, zone cardiache e recupero.
- **Personalizzazione:** Gestisci sveglie, obiettivo passi, meteo [Open-Meteo](https://open-meteo.com/) (fasi lunari e maree), quadranti `.hwt` compatibili (194 × 368), pannello desktop (tray / barra Omarchy), notifiche, controlli musicali MPRIS e **Trova band / telefono**.

## Dati e backup

- L’archivio SQLite locale (`~/.local/share/huawei-band-linux/health.sqlite`) e le esportazioni CSV/JSON non sono cifrati e sono limitati al tuo account utente.
- Importa **Apple Salute XML** da **Archivio → Importa Apple Health XML**.
- Per cambiare PC o eseguire un ripristino, crea un backup cifrato `.bandvault` da **Archivio** o **Band → Backup band**.

## Compilazione da sorgente

Richiede Rust 1.99.1 ([mise.toml](../../mise.toml)), compilatore C, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` e `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Pacchetto Arch: `cd packaging && makepkg -si`. Su Debian/Ubuntu installa `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[Guida iPhone](../../ios/i18n/README.it.md) · [Guida Android](../../android/i18n/README.it.md) · [Privacy e sicurezza](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Crediti](../../NOTICE)
