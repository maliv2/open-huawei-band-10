# Open Band 10 für iPhone

[English](../README.md) · [Türkçe](README.tr.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Für iOS 16+ herunterladen](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 verbindet sich direkt über Bluetooth mit deinem Huawei Band 10. Du kannst deinen Verlauf auch unterwegs synchronisieren und einsehen. Für Wettervorhersagen wird eine Internetverbindung benötigt.

## Installieren und verbinden

1. Lade die unsignierte IPA und `SHA256SUMS` aus demselben Release herunter. Prüfe die Datei vor dem Signieren unter Linux mit `sha256sum -c --ignore-missing SHA256SUMS`. **Signiere die IPA vor der Installation für dein iPhone.** Alternativ öffne `BandRoute.xcodeproj` in Xcode, wähle dein Team und eine eindeutige Bundle-ID unter **Signing & Capabilities** und starte auf deinem Gerät.
2. Synchronisiere ungesicherte Daten auf dem vorherigen Gerät und trenne es. Eine neue Kopplung kann die vorherige Verbindung ersetzen. Wenn das Band bereits mit diesem iPhone arbeitet, verbinde dich erneut ohne Zurücksetzen.
3. Tippe unter **Heute** auf die Gerätekarte, erlaube Bluetooth, wähle **Band 10 suchen** und tippe auf dein Band. Gib bei einer neuen Kopplung dein Profil ein und bestätige am Handgelenk. Wenn die kontofreie Einrichtung angezeigt wird, lies die Hinweise vor dem Fortfahren.
4. Die Synchronisierung startet bei Verbindung. Zum Aktualisieren nach unten ziehen. Falls dein Profil nicht bestätigt wurde, versuche es erneut unter **Band → Profil und Ziele**.

## Tägliche Nutzung

- **Heute und Gesundheit** — Tippe zum Messen auf das Herz- oder Stresssymbol. Öffne eine Karte für Verlauf, Schlafphasen und Wochentrends.
- **Workouts** — Erlaube genauen Standort für Outdoor-Routen. Die Aufzeichnung beginnt bei GPS-Anforderung des Bands und endet beim Stopp oder Verbindungsverlust. Hintergrundaufzeichnung hängt von iOS-Berechtigungen ab.
- **Band** — Verwalte Wecker, kompatible Zifferblätter, Hinweise und Wetter. Wähle eine feste Stadt, um Standortzugriff zu vermeiden. Automatisches Wetter nutzt Apple-Ortsnamen und Open-Meteo-Vorhersagen; Gezeitenschätzungen sind nicht für die Navigation geeignet.
- **Musik und Benachrichtigungen** — Erlaube Medienzugriff für Apple Music. Aktiviere iOS-Benachrichtigungsfreigabe nur, wenn Nachrichten auf dem Band erscheinen sollen.
- **Archiv** — Importiere oder exportiere JSON- und CSV-Dateien bis 128 MiB. Aktiviere vor dem Teilen den Passwortschutz. Exporte enthalten keine GPS-Routen und Kopplungsschlüssel. Erstelle ein Backup, bevor du die App-ID änderst.

## Per WLAN mit Linux verbinden

Lass das Band mit dem iPhone verbunden. Folge den [WLAN-Schritten](../../docs/i18n/README.de.md#mit-linux-über-wlan-nutzen) in einem vertrauenswürdigen Netzwerk und halte den QR-Code privat. Solange die iPhone-App geöffnet ist, kann der PC Messungen anfordern, synchronisieren, Wetter senden und unterstützte Einstellungen ändern.

Die Synchronisierung schließt Lücken der letzten 30 Tage und aktualisiert den letzten Tag. Bestehende lokale Werte haben Vorrang. Gespeicherte Routen werden automatisch nach Linux kopiert. Zum Aufheben wähle **PC vergessen** auf dem iPhone und **iPhone vergessen** unter Linux.

## Entwicklung

Führe im Repository-Stammverzeichnis `./ios/tests/run.sh` für simulierte Bluetooth- und Protokolltests aus. Mit Swift und einem Darwin Swift SDK unter Linux erzeugt `./ios/build-linux.sh` eine unsignierte IPA unter `target/`. GitHub-Releases nutzen Xcode.

Der optionale Linux-Heimdienst (`ios/share.sh`) stellt den neuesten Build unter `/OpenBand10.ipa` per HTTP auf Port 53317 bereit (nur im vertrauenswürdigen Heimnetzwerk verwenden; Signierung bleibt erforderlich).

[Protokollzuordnung](../mapping/README.md) · [Wetterprotokoll](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Danksagungen](../../NOTICE)
