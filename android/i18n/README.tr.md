# Android için Open Band 10

[English](../README.md) · **Türkçe** · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[Android 8.0+ için indir](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10, Android 8.0 (API 26) ve üzeri cihazlarda Huawei Band 10’a doğrudan Bluetooth Low Energy ile bağlanır. Huawei hesabı veya Google Play Hizmetleri gerektirmez, sağlık geçmişini telefonunda saklar ve internet erişimini yalnızca Open-Meteo hava tahminleri için kullanır.

## Kurulum ve bağlantı

1. Aynı sürümden `OpenBand10-v….apk` ve `SHA256SUMS` dosyalarını indir. İndirmeyi `sha256sum -c --ignore-missing SHA256SUMS` ile doğrulayabilirsin. Android isterse bilinmeyen uygulamalara izin ver ve APK dosyasını doğrudan kur.
2. Önceki cihazdaki kaydedilmemiş geçmişi eşitleyip bağlantıyı kes. Yeni eşleştirme önceki bağlantının yerini alabilir. Bileklik zaten bu telefonla çalışıyorsa sıfırlamadan yeniden bağlan.
3. **Bugün** ekranında cihaz kartını aç, Bluetooth izinlerini ver, **Band 10’u ara** seçeneğine dokun ve bilekliğini seç. Yeni eşleştirmede profil bilgilerini gir ve bileklikteki isteği onayla.
4. Bağlantı kurulduğunda eşitleme otomatik başlar ve ön plan servisiyle sürdürülür. Yenilemek için ekranı aşağı çek. Profilin onaylanmadıysa **Bileklik → Profil ve hedefler** bölümünden tekrar dene.

## Günlük kullanım

- **Bugün ve Sağlık** — Canlı nabız veya stres ölçümü başlat; günlük geçmişi, uyku evrelerini, SpO₂ değerlerini ve haftalık eğilimleri incele.
- **Antrenmanlar** — Açık hava GPS rotaları için hassas konum izni ver. Kayıt, bileklik GPS istediğinde başlar ve istek bittiğinde veya bağlantı kesildiğinde sonlanır.
- **Bileklik** — Alarmları, uyumlu kadranları (194 × 368), özel galeri fotoğraflı kadranları, uyarıları, Telefonu Bul özelliğini ve hava durumunu yönet. Otomatik hava durumu Open-Meteo tahminlerini kullanır; kıyı gelgit tahminleri seyir amaçlı değildir.
- **Bildirimler ve müzik** — Open Band 10 için **Bildirim Erişimi** iznini açarak telefon bildirimlerini bilekliğine iletebilir ve tüm müzik uygulamalarını (Spotify, YouTube Music vb.) bileğinden kontrol edebilirsin.
- **Arşiv** — Sağlık geçmişini cihazında yerel olarak JSON, CSV ve yapay zekâ dostu özet biçimlerinde içe veya dışa aktar.

## Wi-Fi ile Linux’a bağlan

Bileklik Android telefonuna bağlı kalsın. Güvendiğin bir ağda [Wi-Fi kurulum adımlarını](../../docs/i18n/README.tr.md#telefon-ve-linuxu-wi-fi-ile-birlikte-kullan) izle: Linux’ta **Bileklik → Telefon · Wi-Fi** altından oturum başlat, Android’de **Bileklik → Linux PC** ekranını açıp QR kodu okut (CameraX + ZXing ile çevrimdışı çalışır).

Şifreli oturum her iki cihazdaki yakın tarihli eksik kayıtları tamamlar ve kayıtlı GPS rotalarını Linux’a kopyalar. Masaüstünden ölçüm başlatmak için Android uygulamasını açık tut.

## Geliştirme

Depo kökünden Gradle ile birim testlerini çalıştırıp APK derleyebilirsin (JDK 17 ve Android SDK 35 gerekir):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Alternatif olarak `./.github/scripts/build-android.sh` betiği APK’yı derler, yapısını ve imzasını doğrular ve `SHA256SUMS` ile birlikte `dist/OpenBand10-v<sürüm>.apk` çıktısını üretir.

[Hava durumu protokolü](../../docs/weather-protocol.md) · [Gizlilik ve güvenlik](../../SECURITY.md) · [Katkılar](../../NOTICE)
