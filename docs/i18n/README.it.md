# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Italiano** · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Scarica l’ultima versione](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Collega il tuo Huawei Band 10 a **Linux, iPhone o Android** via Bluetooth. Ogni app funziona in autonomia, conserva la cronologia sul dispositivo e non richiede alcun account Huawei. Se usi Linux insieme allo smartphone, puoi sincronizzarli via Wi-Fi.

## Scegli la tua app

| | Huawei Band Linux | Open Band 10 per iPhone | Open Band 10 per Android |
|---|---|---|---|
| Download | Ubuntu 24.04 `.deb` o Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| Primo passo | Abbina nelle impostazioni Bluetooth di Linux, poi scegli **Band → Abbina tramite HiChain**. | **Firma l’IPA prima di installarlo.** Apri la scheda dispositivo e tocca **Cerca Band 10**. | Installa l’APK direttamente, apri la scheda dispositivo e tocca **Cerca Band 10**. |
| Funzioni per piattaforma | Pannello desktop, importazione XML Apple Salute e backup cifrati | Percorsi GPS all’aperto e meteo geolocalizzato | Percorsi GPS all’aperto, inoltro notifiche, controllo musicale universale e sincronizzazione QR offline (senza Google Play Services) |
| Guida | [Configurazione e compilazione Linux](linux.it.md) | [Configurazione e firma iPhone](../../ios/i18n/README.it.md) | [Configurazione e compilazione Android](../../android/i18n/README.it.md) |

Per un nuovo abbinamento, inserisci il profilo e conferma sulla band. Se è già connessa a iPhone o Android, usa il Wi-Fi per aggiungere Linux senza ripetere l’abbinamento.

## Cosa fanno tutte e tre le app

- Consulta passi, distanza, calorie, fasi del sonno e allenamenti. Monitora frequenza cardiaca, ossigeno nel sangue e stress nel tempo.
- Avvia misurazioni di battito o stress, imposta sveglie e obiettivi e installa quadranti compatibili.
- Invia meteo, fasi lunari e maree alla band, ricevi notifiche e controlla la musica dal polso. La disponibilità dipende da permessi e firmware.
- Scegli tra **12 lingue integrate** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) gestite da un’unica cartella condivisa [`locales/`](../../locales/i18n/README.it.md) — chiunque può aggiungere una nuova lingua per Linux, iPhone e Android aggiungendo un solo file JSON.

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Schermata Oggi su Linux con totali attività e timeline del sonno">
  <br><em>Huawei Band Linux con dati di esempio</em>
</p>

## Spazio occupato

Tutte e tre le app sono progettate per restare leggere e veloci senza appesantire il dispositivo:

- **Dimensione base ~149× inferiore all’app ufficiale (99,3 % in meno):** Su iPhone **Open Band 10** occupa **4,7 MB** rispetto ai **701,3 MB** di **HUAWEI Health: Europe**, gestendo localmente sincronizzazione giornaliera, cronologia salute, sonno, allenamenti, percorsi GPS, meteo, quadranti, sveglie, notifiche e controlli musicali.
- **Archiviazione locale ottimizzata:**
  - **iOS:** Il formato binario delta-varint + LZFSE ha ridotto *Documenti e dati* sullo stesso dispositivo da **2,6 MB → 1,4 MB (~46 % in meno)** e compresso l’archivio salute di **~40–65×**.
  - **Linux:** La normalizzazione di `health.sqlite` e la compressione giornaliera dei percorsi GPS in `routes.sqlite` hanno ridotto il database locale di **~8,7× (~88,6 % in meno)**.
  - I dati delle versioni precedenti vengono migrati automaticamente senza perdite al primo avvio.

## Uso con Linux via Wi-Fi

Mantieni la band connessa al tuo iPhone o Android. Sulla stessa rete fidata, apri **Band → Telefono · Wi-Fi → Avvia sessione Wi-Fi** su Linux. Sul telefono, apri **Band → PC Linux** e scansiona il codice QR entro tre minuti.

La sessione cifrata colma le lacune nella cronologia recente di entrambi i dispositivi e copia i percorsi GPS salvati su Linux.

[Traduzioni (`locales/`)](../../locales/i18n/README.it.md) · [Privacy e sicurezza](../../SECURITY.md) · [Crediti](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

Questo progetto indipendente non è affiliato a Huawei.
