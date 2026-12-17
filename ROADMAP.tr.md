# Open Huawei Band 10 yol haritası

[English](ROADMAP.md) · **Türkçe** · [Mevcut özellikler](README.tr.md)

Linux ve iPhone doğrudan Bluetooth bağlantısını, yerel geçmişi ve isteğe bağlı Wi-Fi eşitlemesini destekliyor. Aşağıdaki çalışmalar v1.0 için planlanıyor. Henüz belirlenmiş bir yayın tarihi yok.

## Linux ve iPhone

- Kıyı gelgitlerini ve kalan [hava durumu ayrıntılarını](docs/weather-protocol.md) Linux’a eklemek. İki platformun tahminlerini aynı bileklikte karşılaştırmak.
- Açık havada GPS kaydını, yeniden bağlantıyı, arka planda eşitlemeyi, bildirimleri ve müziği gerçek cihazlarda sınamak. iPhone’u ekranı kilitliyken ve açıkken ayrı ayrı denemek.
- Kesilen eşitlemenin devamını iyileştirmek. Tekrar aktarımda farklı ölçümleri korumak ve mükerrer kayıtları önlemek. Düzenleme, silme ve çakışmaların cihazlara nasıl yansıyacağını belirlemek.
- Uzaktan denetimleri genişletmek ve izinleri görünür kılmak. Her isteğin yalnızca bir kez çalıştığını ve erişim kaldırılınca komutların engellendiğini doğrulamak.

## Uzun vadede

- Platformlara özgü arayüzleri koruyarak protokol ve arşiv işlemlerini ortak bir Rust çekirdeğinde toplamak.
- Android, Windows ve macOS için bağımsız kurulum ve çevrimdışı geçmiş desteğini araştırmak.
- İsteğe bağlı, uçtan uca şifreli internet eşitlemesini değerlendirmek. Eşleştirmeyi, yerel geçmişi ve doğrudan eşitlemeyi çevrimdışı kullanılabilir tutmak.
- Ek bileklik modellerini desteklenenler listesine almadan önce sınamak. Her modelde doğrulanan yazılım sürümünü ve özellikleri belgelemek.

## Sürüm kontrolleri

Temiz kurulum, yükseltme, yedekten geri yükleme ve paket bütünlüğü sınanacak. Gizlilik, çeviriler ve lisanslar gözden geçirilecek. Gerçek cihazda yapılan kontroller ayrıca belirtilecek. Bildirim ve veri işleme ilkeleri için [Güvenlik](SECURITY.md) belgesine bakabilirsin.
