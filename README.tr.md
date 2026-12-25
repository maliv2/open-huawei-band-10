# Open Huawei Band 10

[English](README.md) · **Türkçe** · [Deutsch](docs/i18n/README.de.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Italiano](docs/i18n/README.it.md) · [Português](docs/i18n/README.pt.md) · [Русский](docs/i18n/README.ru.md) · [中文](docs/i18n/README.zh.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [العربية](docs/i18n/README.ar.md)

[Son sürümü indir](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Huawei Band 10’u Bluetooth ile **Linux bilgisayarına, iPhone’una veya Android telefonuna** bağla. Üç uygulama da tek başına çalışır, geçmişini cihazında saklar ve Huawei hesabı gerektirmez. Telefonunla birlikte Linux kullanıyorsan Wi-Fi üzerinden eşitleyebilirsin.

## Uygulamanı seç

| | Huawei Band Linux | iPhone için Open Band 10 | Android için Open Band 10 |
|---|---|---|---|
| İndir | Ubuntu 24.04 için `.deb` veya Linux x86_64 için `.tar.gz` | iOS 16 ve üzeri · `OpenBand10-v…-unsigned.ipa` | Android 8.0 ve üzeri · `OpenBand10-v….apk` |
| İlk adım | Linux Bluetooth ayarlarında eşleştir, ardından **Bileklik → HiChain ile eşleştir** seçeneğine bas. | **Kurulumdan önce IPA dosyasını imzala.** Cihaz kartını açıp **Band 10’u ara** seçeneğine dokun. | APK dosyasını doğrudan kur, cihaz kartını açıp **Band 10’u ara** seçeneğine dokun. |
| Platforma özgü özellikler | Masaüstü paneli, Apple Sağlık XML içe aktarma ve şifreli yedekler | Açık hava antrenmanlarında GPS rotaları ve konuma göre hava tahmini | Açık hava GPS rotaları, bildirim iletme, tüm uygulamalarda müzik kontrolü ve Google Play Hizmetleri olmadan çevrimdışı QR eşitleme |
| Kılavuz | [Linux kurulumu ve derleme](docs/linux.tr.md) | [iPhone kurulumu ve imzalama](ios/README.tr.md) | [Android kurulumu ve derleme](android/README.tr.md) |

Yeni eşleştirmede profil bilgilerini gir ve bileklikteki isteği onayla. Bileklik zaten iPhone veya Android telefonuna bağlıysa yeniden eşleştirmeden Wi-Fi ile Linux’u ekleyebilirsin.

## Üç uygulamada da neler yapabilirsin?

- Adım, mesafe, kalori, uyku evreleri ve antrenmanlarını incele. Nabız, kandaki oksijen ve stres düzeyindeki değişimleri takip et.
- Nabız veya stres ölçümü başlat, alarm ve hedeflerini ayarla, uyumlu kadranları yükle.
- Hava tahminini, ay evrelerini ve kıyılarda gelgit bilgilerini bilekliğe gönder; bildirimleri al ve müziği bileğinden yönet. Kullanılabilen özellikler izinlere ve bileklik yazılımına bağlıdır.
- Linux, iPhone ve Android için ortak [`locales/`](locales/README.tr.md) klasörüyle gelen **12 dahili dil** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) arasında geçiş yap — isteyen herkes tek bir JSON dosyası ekleyerek üç platforma birden yeni dil desteği kazandırabilir.

<p align="center">
  <img src="docs/images/today-tr.png" width="520" alt="Linux’ta günlük aktivite toplamları ve uyku evreleriyle Bugün ekranı">
  <br><em>Örnek verilerle Huawei Band Linux</em>
</p>

## Depolama alanı

Üç uygulama da cihazı yormadan, çok düşük depolama kullanımıyla çalışacak şekilde tasarlandı:

- **Resmî uygulamaya göre ~149 kat daha küçük temel uygulama boyutu (%99,3 daha küçük):** iPhone’da **Open Band 10** uygulamasının temel boyutu yalnızca **4,7 MB** iken **HUAWEI Health: Europe** uygulamasının temel boyutu **701,3 MB** — günlük eşitleme, sağlık geçmişi, uyku evreleri, antrenmanlar, GPS rotaları, hava durumu, kadranlar, alarmlar, bildirimler ve müzik kontrolü tamamen yerel olarak sağlanıyor.
- **Optimize edilmiş yerel veri depolaması:**
  - **iOS:** Sağlık arşivinin delta-varint + LZFSE sıkıştırmalı ikili biçime geçirilmesiyle aynı cihazdaki Open Band 10 *Belgeler ve Veriler* alanı **2,6 MB → 1,4 MB’a (~%46 azalma)** düştü; sağlık arşivi dosyasının kendisi **~40–65 kat** küçüldü.
  - **Linux:** `health.sqlite` şemasının normalize edilmesi ve `routes.sqlite` içindeki GPS rotalarının gün bazlı sıkıştırılmasıyla yerel veritabanı boyutu **~8,7 kat (~%88,6 daha az)** küçüldü (ör. iki haftalık kesintisiz kullanımda 2,66 MB → ~304 KB).
  - Eski sürümlerdeki veriler ilk açılışta otomatik ve kayıpsız olarak yeni biçime dönüştürülür.

| Uygulama | Uygulama Boyutu | Belgeler ve Veriler (test cihazında) |
|---|---:|---:|
| HUAWEI Health: Europe (17.0.103) | **701,3 MB** | 217,5 MB* |
| Open Band 10 (optimizasyon öncesi) | **4,7 MB** | 2,6 MB |
| **Open Band 10 (optimize edilmiş)** | **4,7 MB** | **1,4 MB** |

*\*Belgeler ve Veriler boyutu kullanım geçmişine ve önbelleğe göre değişir; yukarıdaki ~149 kat kıyaslaması yalnızca temel uygulama boyutuna (701,3 MB vs 4,7 MB) dayanır.*

<p align="center">
  <img src="docs/images/storage-huawei-health.jpg" width="240" alt="HUAWEI Health: Europe iOS depolama ekranı: 701,3 MB uygulama ve 217,5 MB veri">
  <img src="docs/images/storage-open-band-before.jpg" width="240" alt="Optimizasyon öncesi Open Band 10 iOS depolama ekranı: 4,7 MB uygulama ve 2,6 MB veri">
  <img src="docs/images/storage-open-band-after.jpg" width="240" alt="Optimizasyon sonrası Open Band 10 iOS depolama ekranı: 4,7 MB uygulama ve 1,4 MB veri">
  <br><em>Sol: HUAWEI Health (701,3 MB uygulama) · Orta: Open Band 10 öncesi (4,7 MB uygulama, 2,6 MB veri) · Sağ: Open Band 10 optimize (4,7 MB uygulama, 1,4 MB veri)</em>
</p>

## Telefon ve Linux’u Wi-Fi ile birlikte kullan

Bileklik iPhone veya Android telefonuna bağlı kalsın. İki cihaz da güvendiğin aynı ağdayken Linux’ta **Bileklik → Telefon · Wi-Fi → Wi-Fi oturumu başlat** seçeneğine bas. Telefonunda **Bileklik → Linux PC** bölümünden QR kodunu üç dakika içinde okut.

Şifreli bağlantı, iki cihazdaki yakın tarihli eksik kayıtları tamamlar ve kayıtlı GPS rotalarını Linux’a kopyalar. Masaüstünden ölçüm başlatmak için telefon uygulamasını açık tut. Linux, geçmişi ve rotaları yerel veritabanlarında şifresiz saklar.

[Çeviriler (`locales/`)](locales/README.tr.md) · [Gizlilik ve güvenlik](SECURITY.md) · [Katkılar](NOTICE) · [AGPL-3.0-or-later](LICENSE)

Bu bağımsız projenin Huawei ile resmî bir bağlantısı yoktur.
