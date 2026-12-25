# Open Band 10 per Android

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Italiano** · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Scarica per Android 8.0+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 si collega direttamente al tuo Huawei Band 10 tramite Bluetooth Low Energy su Android 8.0 (API 26) e versioni successive. Funziona senza account Huawei né Google Play Services, salva la cronologia salute sul telefono e usa Internet solo per le previsioni Open-Meteo.

## Installa e collega

1. Scarica `OpenBand10-v….apk` e `SHA256SUMS` dalla stessa release. Puoi verificare il file con `sha256sum -c --ignore-missing SHA256SUMS`. Consenti l’installazione di app sconosciute se Android lo richiede, quindi installa direttamente l’APK.
2. Sincronizza eventuali dati non salvati sul dispositivo precedente e disconnettilo. Un nuovo abbinamento può sostituire la connessione precedente. Se la band funziona già con questo telefono, riconnetti senza ripristinarla.
3. Apri la scheda dispositivo su **Oggi**, consenti i permessi Bluetooth, scegli **Cerca Band 10** e seleziona la tua band. Per un nuovo abbinamento, compila il profilo e conferma dal polso.
4. La sincronizzazione si avvia automaticamente alla connessione e resta attiva tramite servizio in primo piano. Trascina verso il basso per aggiornare. Se il profilo non è stato confermato, riprova in **Band → Profilo e obiettivi**.

## Uso quotidiano

- **Oggi e Salute** — Avvia una misurazione in tempo reale di battito o stress ed esplora cronologia giornaliera, fasi del sonno, SpO₂ e tendenze settimanali.
- **Allenamenti** — Consenti la posizione precisa per i percorsi GPS all’aperto. La registrazione inizia quando la band richiede il GPS e termina quando si ferma o si disconnette.
- **Band** — Gestisci sveglie, quadranti compatibili (194 × 368), quadranti foto dalla galleria, avvisi, Trova telefono e meteo. Il meteo automatico usa Open-Meteo; le stime delle maree non sono adatte alla navigazione.
- **Notifiche e musica** — Attiva l’**Accesso alle notifiche** per Open Band 10 per inoltrare le notifiche al polso e controllare la musica nelle app multimediali (Spotify, YouTube Music, ecc.).
- **Archivio** — Importa o esporta riepiloghi sanitari in JSON, CSV e formato pronto per l’IA localmente sul dispositivo.

## Collega a Linux via Wi-Fi

Mantieni la band connessa al telefono Android. Segui i [passaggi Wi-Fi](../../docs/i18n/README.it.md#uso-con-linux-via-wi-fi) su una rete fidata: avvia una sessione su Linux da **Band → Telefono · Wi-Fi**, poi apri **Band → PC Linux** su Android e scansiona il codice QR (offline tramite CameraX + ZXing).

La sessione cifrata colma le lacune nella cronologia recente su entrambi i dispositivi e copia i percorsi GPS salvati su Linux. Tieni aperta l’app Android per avviare misurazioni dal desktop.

## Sviluppo

Dalla radice del repository, esegui i test unitari e compila l’APK con Gradle (richiesti JDK 17 e Android SDK 35):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Oppure esegui `./.github/scripts/build-android.sh` per compilare, verificare struttura e firma dell’APK e generare `dist/OpenBand10-v<version>.apk` con `SHA256SUMS`.

[Protocollo meteo](../../docs/weather-protocol.md) · [Privacy e sicurezza](../../SECURITY.md) · [Crediti](../../NOTICE)
