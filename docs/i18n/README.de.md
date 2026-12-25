# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Neueste Version herunterladen](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Verbinde dein Huawei Band 10 über Bluetooth mit **Linux, iPhone oder Android**. Jede App funktioniert eigenständig, speichert deinen Verlauf lokal auf dem Gerät und benötigt kein Huawei-Konto. Wenn du Linux zusammen mit deinem Smartphone nutzt, kannst du beide über WLAN synchronisieren.

## App auswählen

| | Huawei Band Linux | Open Band 10 für iPhone | Open Band 10 für Android |
|---|---|---|---|
| Download | Ubuntu 24.04 `.deb` oder Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| Erster Schritt | In den Linux-Bluetooth-Einstellungen koppeln, dann **Band → Über HiChain koppeln** wählen. | **IPA vor der Installation signieren.** Gerätekarte öffnen und **Band 10 suchen** tippen. | APK direkt installieren, Gerätekarte öffnen und **Band 10 suchen** tippen. |
| Plattformfunktionen | Desktop-Panel, Apple-Health-XML-Import und verschlüsselte Backups | Outdoor-GPS-Routen und standortbasierte Wettervorhersagen | Outdoor-GPS-Routen, Benachrichtigungsweiterleitung, universelle Musiksteuerung und Offline-QR-Sync (ohne Google Play Services) |
| Anleitung | [Linux-Einrichtung und Build-Anleitung](linux.de.md) | [iPhone-Einrichtung und Signierung](../../ios/i18n/README.de.md) | [Android-Einrichtung und Build-Anleitung](../../android/i18n/README.de.md) |

Gib bei einer neuen Kopplung dein Profil ein und bestätige auf dem Band. Wenn das Band bereits mit deinem iPhone oder Android-Smartphone verbunden ist, nutze WLAN, um Linux ohne erneutes Koppeln hinzuzufügen.

## Funktionen aller drei Apps

- Schritte, Distanz, Kalorien, Schlafphasen und Workouts einsehen. Herzfrequenz, Blutsauerstoff und Stress im Zeitverlauf verfolgen.
- Herzfrequenz- oder Stressmessung starten, Wecker und Ziele festlegen und kompatible Zifferblätter installieren.
- Wettervorhersagen, Mondphasen und Gezeiten ans Band senden, Benachrichtigungen empfangen und Musik vom Handgelenk aus steuern. Verfügbarkeit hängt von Berechtigungen und Firmware ab.
- Zwischen **12 integrierten Sprachen** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) wechseln, bereitgestellt über einen gemeinsamen [`locales/`](../../locales/i18n/README.de.md)-Ordner — jeder kann durch Hinzufügen einer einzigen JSON-Datei eine neue Sprache für Linux, iPhone und Android ergänzen.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Linux-Heute-Ansicht mit Tagesaktivität und Schlafverlauf">
  <br><em>Huawei Band Linux mit Beispieldaten</em>
</p>

## Speicherbedarf

Alle drei Apps sind schlank und schnell konzipiert, ohne dein Gerät zu belasten:

- **~149× kleinere Basis-App-Größe als die offizielle App (99,3 % kleiner):** Auf dem iPhone hat **Open Band 10** eine Basisgröße von **4,7 MB** gegenüber **701,3 MB** bei **HUAWEI Health: Europe** — bei lokaler Verwaltung von täglicher Synchronisierung, Gesundheitsverlauf, Schlafphasen, Workouts, GPS-Routen, Wetter, Zifferblättern, Weckern, Benachrichtigungen und Musiksteuerung.
- **Optimierte lokale Datenspeicherung:**
  - **iOS:** Ein Delta-Varint + LZFSE-Binärformat reduzierte *Dokumente & Daten* auf demselben Gerät von **2,6 MB → 1,4 MB (~46 % weniger)** und verkleinerte die Archivdatei um **~40–65×**.
  - **Linux:** Normalisiertes `health.sqlite` und tageweise komprimierte GPS-Routen in `routes.sqlite` verringerten die lokale Datenbankgröße um **~8,7× (~88,6 % weniger)**.
  - Bestehende Daten früherer Versionen werden beim ersten Start automatisch und verlustfrei migriert.

## Mit Linux über WLAN nutzen

Lass das Band mit deinem iPhone oder Android-Smartphone verbunden. Öffne im selben vertrauenswürdigen Netzwerk unter Linux **Band → Telefon · WLAN → WLAN-Sitzung starten**. Öffne auf dem Smartphone **Band → Linux-PC** und scanne den QR-Code innerhalb von drei Minuten.

Die verschlüsselte Sitzung schließt Lücken im aktuellen Verlauf beider Geräte und kopiert gespeicherte GPS-Routen nach Linux.

[Übersetzungen (`locales/`)](../../locales/i18n/README.de.md) · [Datenschutz und Sicherheit](../../SECURITY.md) · [Danksagungen](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

Dieses unabhängige Projekt steht in keiner Verbindung zu Huawei.
