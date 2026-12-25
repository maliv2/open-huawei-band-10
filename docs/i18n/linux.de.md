# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · **Deutsch** · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [Übersicht](README.de.md)

## Erste Schritte

Du benötigst ein Huawei Band 10 und einen Linux-PC mit Bluetooth LE. Dieses unabhängige Projekt steht in keiner Verbindung zu Huawei.

1. **App installieren.** Lade das Ubuntu 24.04-Paket (`.deb`) oder das Linux x86_64-Archiv (`.tar.gz`) unter [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) herunter. Öffne das Paket mit deinem Installer oder entpacke das Archiv und starte `huawei-band-linux`.
2. **In Linux koppeln.** Öffne die Bluetooth-Einstellungen und kopple dein Band 10. Stelle sicher, dass der Schlüsselbund entsperrt ist.
3. **Am Handgelenk bestätigen.** Wähle in der App **Band → Über HiChain koppeln**, gib Größe, Gewicht, Geburtsdatum und Geschlecht ein und bestätige am Band. Die App speichert den Schlüssel und verbindet sich beim nächsten Start automatisch.
4. **Unter Heute → Alles synchronisieren** auswählen. In den **Einstellungen** kannst du automatische Synchronisierung (15/30/60 Min.), Theme und eine der 12 App-Sprachen wählen. Die Sprache des Bands bleibt unverändert.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="Heute-Ansicht mit Aktivität, Schlafverlauf und Akkustand">
  <br><em>Heute-Ansicht im Dunkelmodus mit Schlafverlauf und Tageswerten (Beispieldaten).</em>
</p>

## Tägliche Nutzung

- **Live-Messung:** Wähle unter **Heute** **Herzfrequenz** oder **Stress** (für Stress ca. 40 Sekunden ruhig bleiben).
- **Schlaf & Trends:** Bewege den Mauszeiger über **Schlafphasen** oder nutze die Pfeiltasten; vergleiche Tage unter **Gesundheit → Gesamtschlaf** und exportiere Berichte in die Zwischenablage.
- **Workouts:** Wähle eine Einheit unter **Workouts**, um Herzfrequenz-, SpO₂- und Zonenverläufe sowie Erholungszeiten anzuzeigen.
- **Band anpassen:** Verwalte Wecker, Schrittziel, [Open-Meteo](https://open-meteo.com/)-Wetter (inkl. Mondphasen & Gezeiten), kompatible `.hwt`-Zifferblätter (194 × 368), Desktop-Panel (System-Tray / Omarchy-Leiste), Benachrichtigungen, MPRIS-Musiksteuerung und **Band / Telefon suchen**.

## Daten & Backups

- Das lokale SQLite-Archiv (`~/.local/share/huawei-band-linux/health.sqlite`) sowie CSV/JSON-Exporte sind unverschlüsselt und auf dein Benutzerkonto beschränkt.
- **Apple Health XML** lässt sich unter **Archiv → Apple Health XML importieren** einlesen.
- Für den Gerätewechsel oder Werksreset erstelle ein verschlüsseltes `.bandvault`-Backup (**Archiv** bzw. **Band → Band-Backup**).

## Aus dem Quellcode bauen

Benötigt werden Rust 1.99.1 ([mise.toml](../../mise.toml)), C-Compiler, `pkg-config`, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ, D-Bus, `secret-tool` und `curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Für ein Arch-Paket: `cd packaging && makepkg -si`. Unter Debian/Ubuntu installiere `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[iPhone-Anleitung](../../ios/i18n/README.de.md) · [Android-Anleitung](../../android/i18n/README.de.md) · [Datenschutz und Sicherheit](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [Danksagungen](../../NOTICE)
