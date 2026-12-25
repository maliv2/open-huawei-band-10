# iPhone için Open Band 10

[English](../README.md) · **Türkçe** · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

[iOS 16 ve üzeri için indir](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10, Huawei Band 10’a Bluetooth üzerinden doğrudan bağlanır. Bilgisayar yanında olmasa da geçmişini eşitleyebilir ve inceleyebilirsin. Hava tahminleri için internet gerekir.

## Kurulum ve bağlantı

1. İmzasız IPA ile `SHA256SUMS` dosyasını aynı sürümden indir. İmzalamadan önce Linux’ta `sha256sum -c --ignore-missing SHA256SUMS` ile doğrula. **Kurulumdan önce IPA dosyasını iPhone’un için imzala.** Xcode kullanıyorsan `BandRoute.xcodeproj` dosyasını aç, **Signing & Capabilities** altında takımını ve benzersiz bir uygulama kimliği seçip cihazında çalıştır.
2. Önceki cihazda bekleyen verileri eşitle ve bağlantıyı kes. Yeni eşleşme eskisinin yerini alabilir. Bileklik bu iPhone’la zaten çalışıyorsa sıfırlamadan yeniden bağlan.
3. **Bugün** ekranındaki cihaz kartına dokun, Bluetooth izni ver ve **Band 10’u ara** ile bilekliğini seç. İlk eşleştirmede profilini doldur ve bileğinde onayla. Hesapsız kurulumu tamamlaman istenirse devam etmeden önce açıklamaları oku.
4. Bağlantı kurulunca eşitleme başlar. Yenilemek için ekranı aşağı çek. Profil gönderimi onaylanmadıysa **Bileklik → Profil ve hedefler** bölümünden tekrar dene.

## Günlük kullanım

- **Bugün ve Sağlık** — Ölçüm için kalp veya stres simgesine dokun. Geçmişini, uyku evrelerini ve haftalık değişimleri görmek için kartı aç.
- **Antrenmanlar** — Açık hava rotaları için tam konum izni ver. Kayıt, bileklik GPS istediğinde başlar. İstek sona erdiğinde veya bağlantı kesildiğinde durur. Arka planda kayıt iOS izinlerine bağlıdır. Rotayı ve ölçümleri görmek için antrenmanı seç.
- **Bileklik** — Alarmları, uyumlu kadranları, uyarıları ve hava durumunu yönet. Konum izni vermeden sabit şehir seçebilirsin. Otomatik modda yer adları Apple’dan, tahminler Open-Meteo’dan alınır. Gelgit tahminlerini deniz seyrinde kullanma.
- **Müzik ve bildirimler** — Apple Music için medya erişimine izin ver. Mesajlarını bileklikte görmek istiyorsan iOS bildirim paylaşımını aç. Destek, bileklik yazılımına ve ses çıkışına göre değişir.
- **Arşiv** — 128 MiB’a kadar JSON ve CSV dosyalarını içe veya dışa aktar. Paylaşmadan önce parola korumasını aç. GPS rotaları ve eşleşme anahtarları dışa aktarılmaz. Uygulama kimliğini değiştirmeden önce yedek al.

## Linux’a Wi-Fi ile bağlan

Bileklik iPhone’a bağlı kalsın. Güvendiğin bir ağda [Wi-Fi kurulumunu](../../docs/i18n/README.tr.md) tamamla. QR kodunu gizli tut. Telefon uygulaması açıkken bilgisayardan ölçüm başlatabilir, eşitleme yapabilir, hava durumunu gönderebilir ve desteklenen ayarları değiştirebilirsin.

Eşitleme son 30 gündeki eksikleri tamamlar ve oturum sırasında son günü yeniler. Mevcut yerel kayıtlar önceliklidir. Düzenleme ve silmeler diğer cihaza aktarılmaz. Kayıtlı rotalar otomatik olarak Linux’a kopyalanır. Erişimi kaldırmak için iPhone’da **PC’yi unut**, Linux’ta **iPhone’u unut** seçeneklerini kullan.

## Geliştirme

Depo kökünde `./ios/tests/run.sh` ile Bluetooth simülasyonunu ve protokol testlerini çalıştır. Bu testler iOS izinlerini, arka planda çalışmayı veya fiziksel bilekliği doğrulamaz. Linux’ta Swift ve Darwin Swift SDK ile `./ios/build-linux.sh` komutu imzasız IPA’yı `target/` altında oluşturur. GitHub sürümleri Xcode ile derlenir.

İsteğe bağlı Linux ev ağı servisi (`ios/share.sh`) son tamamlanan paketi 53317 numaralı portta HTTP üzerinden `/OpenBand10.ipa` adresinde sunar. Yalnızca güvendiğin ev ağında kullan. Kurulum için imza gerekir.

[Protokol haritası](../mapping/README.tr.md) · [Hava durumu protokolü](../../docs/weather-protocol.md) · [Katkılar](../../NOTICE)
