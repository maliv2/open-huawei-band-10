# Open Band 10 per iPhone

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Italiano** · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Scarica per iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 si collega direttamente al tuo Huawei Band 10 tramite Bluetooth. Puoi sincronizzare e consultare la cronologia anche lontano dal computer. Le previsioni meteo richiedono accesso a Internet.

## Installa e collega

1. Scarica l’IPA non firmato e `SHA256SUMS` dalla stessa release. Verifica il file prima della firma su Linux con `sha256sum -c --ignore-missing SHA256SUMS`. **Firma l’IPA per il tuo iPhone prima dell’installazione.** In alternativa apri `BandRoute.xcodeproj` in Xcode, scegli il tuo team e un Bundle ID univoco in **Signing & Capabilities**, poi esegui sul dispositivo.
2. Sincronizza eventuali dati non salvati sul dispositivo precedente e disconnettilo. Un nuovo abbinamento può sostituire la connessione precedente. Se la band funziona già con questo iPhone, riconnetti senza ripristinare.
3. Tocca la scheda dispositivo in **Oggi**, consenti il Bluetooth, scegli **Cerca Band 10** e seleziona la tua band. Per un nuovo abbinamento compila il profilo e conferma dal polso.
4. La sincronizzazione inizia alla connessione. Trascina verso il basso per aggiornare. Se il profilo non è stato confermato, riprova in **Band → Profilo e obiettivi**.

## Uso quotidiano

- **Oggi e Salute** — Tocca l’icona cuore o stress per misurare. Apri una scheda per cronologia, fasi del sonno e tendenze settimanali.
- **Allenamenti** — Consenti la posizione precisa per i percorsi all’aperto. La registrazione inizia quando la band richiede il GPS e termina quando si ferma o si disconnette.
- **Band** — Gestisci sveglie, quadranti compatibili, avvisi e meteo. Scegli una città fissa per evitare l’accesso alla posizione. Il meteo automatico usa i nomi luogo Apple e Open-Meteo; le stime delle maree non sono adatte alla navigazione.
- **Musica e notifiche** — Consenti l’accesso multimediale per Apple Music. Attiva la condivisione notifiche iOS solo se vuoi vedere i messaggi sulla band.
- **Archivio** — Importa o esporta file JSON e CSV fino a 128 MiB. Attiva la password prima di condividere. Le esportazioni escludono percorsi GPS e chiavi di abbinamento.

## Collega a Linux via Wi-Fi

Mantieni la band connessa all’iPhone. Segui i [passaggi Wi-Fi](../../docs/i18n/README.it.md#uso-con-linux-via-wi-fi) su una rete fidata e tieni privato il codice QR. Con l’app telefono aperta, il PC può richiedere misurazioni, sincronizzare, inviare il meteo e modificare le impostazioni supportate.

La sincronizzazione colma le lacune degli ultimi 30 giorni e aggiorna la giornata corrente. I valori locali esistenti hanno priorità e i percorsi salvati vengono copiati automaticamente su Linux. Per revocare l’accesso scegli **Dimentica PC** su iPhone e **Dimentica iPhone** su Linux.

## Sviluppo

Dalla radice del repository esegui `./ios/tests/run.sh` per i test simulati Bluetooth e protocollo. Con Swift e un Darwin Swift SDK su Linux, `./ios/build-linux.sh` crea un IPA non firmato in `target/`. Le release GitHub usano Xcode.

Il servizio domestico opzionale su Linux (`ios/share.sh`) espone l’ultima build su `/OpenBand10.ipa` via HTTP sulla porta 53317 (usa solo su rete domestica fidata; la firma resta obbligatoria).

[Mappatura protocollo](../mapping/README.md) · [Protocollo meteo](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Crediti](../../NOTICE)
