# Open Band 10 für Android

[English](../README.md) · [Türkçe](README.tr.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Für Android 8.0+ herunterladen](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 verbindet sich unter Android 8.0 (API 26) und neuer direkt per Bluetooth Low Energy mit deinem Huawei Band 10. Die App funktioniert ohne Huawei-Konto oder Google Play Services, speichert deinen Gesundheitsverlauf lokal auf dem Smartphone und nutzt das Internet nur für Open-Meteo-Wettervorhersagen.

## Installieren und verbinden

1. Lade `OpenBand10-v….apk` und `SHA256SUMS` aus demselben Release herunter. Du kannst den Download mit `sha256sum -c --ignore-missing SHA256SUMS` prüfen. Erlaube die Installation aus unbekannten Quellen, falls Android danach fragt, und installiere die APK direkt.
2. Synchronisiere ungesicherte Daten auf dem vorherigen Gerät und trenne es. Eine neue Kopplung kann die vorherige Verbindung ersetzen. Wenn das Band bereits mit diesem Smartphone funktioniert, verbinde dich erneut, ohne es zurückzusetzen.
3. Öffne die Gerätekarte unter **Heute**, erlaube Bluetooth-Berechtigungen, wähle **Band 10 suchen** und tippe auf dein Band. Gib bei einer neuen Kopplung dein Profil ein und bestätige am Handgelenk.
4. Die Synchronisierung startet automatisch bei Verbindung und bleibt über einen Vordergrunddienst aktiv. Zum Aktualisieren nach unten ziehen. Falls dein Profil nicht bestätigt wurde, versuche es erneut unter **Band → Profil und Ziele**.

## Tägliche Nutzung

- **Heute und Gesundheit** — Starte eine Live-Herzfrequenz- oder Stressmessung und erkunde Tagesverlauf, Schlafphasen, SpO₂ und Wochentrends.
- **Workouts** — Erlaube genauen Standort für Outdoor-GPS-Routen. Die Aufzeichnung startet, wenn das Band GPS anfordert, und endet beim Stopp oder Verbindungsverlust.
- **Band** — Verwalte Wecker, kompatible Zifferblätter (194 × 368), eigene Galerie-Foto-Zifferblätter, Hinweise, Telefon suchen und Wetter. Automatisches Wetter nutzt Open-Meteo; Gezeitenschätzungen sind nicht für die Navigation geeignet.
- **Benachrichtigungen und Musik** — Aktiviere den **Benachrichtigungszugriff** für Open Band 10, um Benachrichtigungen ans Band weiterzuleiten und Musik in Medien-Apps (Spotify, YouTube Music usw.) zu steuern.
- **Archiv** — Importiere oder exportiere JSON-, CSV- und KI-fähige Gesundheitsberichte lokal auf deinem Gerät.

## Per WLAN mit Linux verbinden

Lass das Band mit deinem Android-Smartphone verbunden. Folge den [WLAN-Schritten](../../docs/i18n/README.de.md#mit-linux-über-wlan-nutzen) in einem vertrauenswürdigen Netzwerk: Starte unter Linux eine Sitzung über **Band → Telefon · WLAN**, öffne dann unter Android **Band → Linux-PC** und scanne den QR-Code (offline per CameraX + ZXing).

Die verschlüsselte Sitzung schließt Lücken im aktuellen Verlauf beider Geräte und kopiert gespeicherte GPS-Routen nach Linux. Lass die Android-App geöffnet, um Messungen vom Desktop auszulösen.

## Entwicklung

Führe im Repository-Stammverzeichnis Unit-Tests und APK-Build mit Gradle aus (JDK 17 und Android SDK 35 erforderlich):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Oder führe `./.github/scripts/build-android.sh` aus, um die APK zu bauen, Struktur und Signatur zu prüfen und `dist/OpenBand10-v<version>.apk` samt `SHA256SUMS` zu erzeugen.

[Wetterprotokoll](../../docs/weather-protocol.md) · [Datenschutz und Sicherheit](../../SECURITY.md) · [Danksagungen](../../NOTICE)
