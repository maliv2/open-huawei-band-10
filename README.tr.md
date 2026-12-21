# Open Huawei Band 10

[English](README.md) · **Türkçe** · [Son sürümü indir](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Huawei Band 10’u Bluetooth ile **Linux bilgisayarına veya iPhone’una** bağla. Her iki uygulama da tek başına çalışır, geçmişini cihazında saklar ve Huawei hesabı gerektirmez. İkisini birlikte kullanıyorsan Wi-Fi üzerinden eşitleyebilirsin.

## Uygulamanı seç

| | Huawei Band Linux | iPhone için Open Band 10 |
|---|---|---|
| İndir | Ubuntu 24.04 için `.deb` veya Linux x86_64 için `.tar.gz` | iOS 16 ve üzeri · `OpenBand10-v…-unsigned.ipa` |
| İlk adım | Linux Bluetooth ayarlarında eşleştir, ardından **Bileklik → HiChain ile eşleştir** seçeneğine bas. | **Kurulumdan önce IPA dosyasını imzala.** Cihaz kartını açıp **Band 10’u ara** seçeneğine dokun. |
| Platforma özgü özellikler | Masaüstü paneli, Apple Sağlık XML içe aktarma ve şifreli yedekler | Açık hava antrenmanlarında GPS rotaları ve konuma göre hava tahmini |
| Kılavuz | [Linux kurulumu ve derleme](docs/linux.tr.md) | [iPhone kurulumu ve imzalama](ios/README.tr.md) |

Yeni eşleştirmede profil bilgilerini gir ve bileklikteki isteği onayla. Bileklik zaten iPhone’a bağlıysa yeniden eşleştirmeden Wi-Fi ile Linux’u ekleyebilirsin.

## İki uygulamada da neler yapabilirsin?

- Adım, mesafe, kalori, uyku evreleri ve antrenmanlarını incele. Nabız, kandaki oksijen ve stres düzeyindeki değişimleri takip et.
- Nabız veya stres ölçümü başlat, alarm ve hedeflerini ayarla, uyumlu kadranları yükle.
- Hava tahminini, ay evrelerini ve kıyılarda gelgit bilgilerini bilekliğe gönder; bildirimleri al ve müziği bileğinden yönet. Kullanılabilen özellikler izinlere ve bileklik yazılımına bağlıdır.

<p align="center">
  <img src="docs/today-tr.png" width="520" alt="Linux’ta günlük aktivite toplamları ve uyku evreleriyle Bugün ekranı">
  <br><em>Örnek verilerle Huawei Band Linux</em>
</p>

## İkisini birlikte kullan

Bileklik iPhone’a bağlı kalsın. İki cihaz da güvendiğin aynı ağdayken Linux’ta **Bileklik → iPhone · Wi-Fi → Wi-Fi oturumu başlat** seçeneğine bas. iPhone’da **Bileklik → Linux PC** bölümünden QR kodunu üç dakika içinde okut.

Şifreli bağlantı, iki cihazdaki yakın tarihli eksik kayıtları tamamlar ve kayıtlı GPS rotalarını Linux’a kopyalar. Masaüstünden ölçüm başlatmak için iPhone uygulamasını açık tut. Linux, geçmişi ve rotaları yerel veritabanlarında şifresiz saklar.

[Gizlilik ve güvenlik](SECURITY.md) · [Yol haritası](ROADMAP.tr.md) · [Katkılar](NOTICE) · [AGPL-3.0-or-later](LICENSE)

Bu bağımsız projenin Huawei ile resmî bir bağlantısı yoktur.
