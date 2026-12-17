# Open Huawei Band 10

[English](README.md) · **Türkçe**　|　[Linux ve iPhone için indir](https://github.com/maliv2/open-huawei-band-10/releases/latest) · [Kaynaktan derle](#kaynaktan-derleme)

Huawei Band 10’unu Bluetooth üzerinden Linux’a bağla. Uykunu ve antrenmanlarını incele, bilgisayarda çalan müziği bileğinden yönet. Sağlık geçmişin bilgisayarında kalır. Huawei hesabı gerekmez.

<p align="center">
  <img src="docs/today-tr.png" width="560" alt="Bugün ekranında 12.569 adım, 7 saat 15 dakika uyku, uyku evreleri ve yüzde 78 pil">
  <br><em>Koyu temada Bugün ekranı, uyku evreleri ve günlük toplamlar. Tüm görsellerde örnek veriler kullanıldı.</em>
</p>

<p align="center">
  <img src="docs/panel-tr.png" width="480" alt="Omarchy panelinde Band 10 pil seviyesi, altı günlük gösterge ve uyku evrelerinin dağılımı">
  <br><em>Omarchy’de sağ üstteki bileklik simgesine tıklayarak uyku evrelerini inceleyebilir, nabız veya stres ölçümü başlatabilirsin.</em>
</p>

## İlk kurulum

Huawei Band 10 ve Bluetooth LE destekli bir Linux bilgisayar gerekir. Bu bağımsız projenin Huawei ile resmî bir bağlantısı yoktur.

1. **Uygulamayı kur.** [Sürümler](https://github.com/maliv2/open-huawei-band-10/releases/latest) sayfasından Ubuntu 24.04 paketini (`.deb`) veya Linux x86_64 arşivini (`.tar.gz`) indir. Paketi yazılım yöneticinle aç veya arşivi çıkarıp `huawei-band-linux` dosyasını çalıştır.
2. **Türkçeye geç.** Uygulama ilk açılışta İngilizcedir. Sağ üstteki dişliden **Settings → App language → Türkçe** seçeneğini seçip kaydet. Uygulama yeniden başlar. Bilekliğin dili değişmez.
3. **Bilekliği bağla.** Linux’un Bluetooth ayarlarından Band 10’u eşleştir. Sistem anahtarlığının kilidini aç. Uygulamada **Bileklik → HiChain ile eşleştir** seçeneğine bas. Yeni eşleştirmede boy, kilo, doğum tarihi ve cinsiyet bilgilerini gir. Bileklikteki isteği onayla ve kurulumdan sonra otomatik nabız ayarını kontrol et. Uygulama anahtarı kaydeder ve sonraki açılışta otomatik bağlanmayı dener.
4. **Bugün → Tümünü eşitle** ile ilk kayıtları al. **Ayarlar** bölümünde temayı değiştirebilir, 15, 30 veya 60 dakikada bir otomatik eşitlemeyi açabilirsin.

> Yeni Bugün ekranı, antrenman grafikleri, masaüstü paneli ve yerel kadran yükleme özelliği v0.3.0 ve sonraki sürümlerde kullanılabilir.

## Gününü takip et

- **Canlı ölçüm yap.** **Bugün** ekranında **Nabız** veya **Stres** kartına bas. Durdurmak için aynı karta tekrar bas. Stres ölçümü sırasında yaklaşık 40 saniye hareketsiz kal. Canlı nabız ölçülemezse son 30 dakikadan bir kayıt gösterilebilir. Karttaki saati kontrol et.
- **Geceyi incele.** İmleci **Uyku evreleri** grafiğinde gezdir veya grafiğe odaklanıp yön tuşlarını kullan. Şekerlemeler toplam uykuya eklenir, uyanık geçen süre ayrı gösterilir. **Uyku özetini kopyala** ile evreleri ve ölçümleri panoya alabilirsin.
- **Günleri karşılaştır.** **Sağlık → Toplam uyku** grafiğinde bir sütunun üzerine gelerek hafif uyku, derin uyku, REM ve şekerleme sürelerini gör. **Bugün** gece yarısından önce başlayan uykuyu da hesaba katar. **Sağlık** ise kayıtları takvim günlerine ayırır.

### Antrenmanını incele

**Antrenmanlar** sekmesinden bir kayıt seç. Aşağıdaki iki grafik aynı 40 dakikalık koşuda nabzın ve kan oksijeninin nasıl değiştiğini gösteriyor. Her nokta bir dakikanın ortalamasıdır. Boşluklar o sırada ölçüm olmadığını gösterir.

Bölge süreleri, dakikalık nabız ortalamaları ve bileklik için kaydedilen eşiklerle tahmin edilir. Kayıtlı eşik yoksa varsayılanlar kullanılır. Ölçüm olmayan dakikalar ve ısınma eşiğinin altındaki değerler hesaba katılmaz. Son antrenmanların toparlanma sürelerini almak için **Antrenmanlar** verilerini yeniden eşitle. Bileklik süre bildirdiğinde yüzde, bu sürenin antrenman bitiminden itibaren ne kadarının geçtiğini gösterir.

<p align="center">
  <img src="docs/workout-tr.png" width="520" alt="5,80 kilometrelik açık hava koşusunda 08.10 ile 08.50 arasındaki nabız ve SpO₂ grafikleri">
</p>

**Grafikler görünmüyor mu?** Antrenman eşitlemesi yalnızca özeti getirir. Aynı kaynaktan ölçümleri de almak için antrenmandan sonraki 24 saat içinde **Aktivite** verilerini eşitle. **Sağlık** ve **Antrenmanlar** aynı tarih aralığını kullanır.

### Open Band 10 · iPhone ve Linux

[Open Band 10](ios/README.md) · Beta 33

Bilekliği iPhone’a bağlı bırak. İki cihaz aynı yerel ağdayken Linux’ta **Bileklik → iPhone · Wi-Fi → Wi-Fi oturumu başlat** seçeneğini aç. Linux kendi boşta olan Bluetooth bağlantısını bırakır ve oturum boyunca doğrudan bağlantı denemelerini duraklatır. Yeniden eşleştirme gerekmez.

1. iPhone’da **Bileklik → Linux PC** bölümüne gir. Kendi bilgisayarındaki yeni QR kodunu üç dakika içinde okut veya oturum kodunu gir. Bilgisayarda QR için `qrencode`, ağ adresi için `ip` kullanılır.
2. Eşitleme son 30 günün eksik bileklik kayıtlarını iki yönde ekler. Adım, mesafe, enerji, nabız, dinlenme nabzı, SpO₂, stres, uyku ve antrenman özetleri aktarılır. Açık oturumda son gün 15 dakikada bir eşitlenir. Aynı tür ve başlangıç zamanında yerel değer korunur. Silmeler ve düzeltmeler karşı cihaza yayılmaz. Tek bileklik kullanımı hedeflenir.
3. QR bölümü yalnızca bağlantıyı yönetir. Linux’ta **Bugün** sekmesindeki nabız veya stres kartına tıkla. Aynı karta tekrar tıklayarak iptal edebilirsin. **Eşitle** tüm sağlık verilerini günceller. Linux tek kategori istese de iPhone tüm verileri eşitler. **Bileklik** sekmesinde saat, hava durumu, bulma ve sekiz ayar bulunur. Ayarlar iPhone’daki son seçimleri gösterir. Tüm kayıtlı GPS rotaları PC’ye otomatik aktarılır. Rotalar PC’de antrenmanlarla zamanlarına göre eşleşir. İki Linux veritabanı da diskte şifresizdir.
4. Open Band 10 ön planda kalsın. Tek seferde bir istek işlenir. 90 saniyeyi aşan istekler düşer. İptal, önceden uygulanmış değişiklikleri geri almaz. Eşleşme iki cihazın anahtarlığında saklanır. Aynı ağda uygulamayı tekrar açınca eşitleme başlar. iOS izin verdiğinde arka planda son günün sağlık kayıtları da eşitlenir. Zamanlama değişebilir. Erişimi kaldırmak için Linux’ta **iPhone’u unut**, iPhone’da **PC’yi unut** seçeneğini kullan. PC adresi değişirse eşleşmeyi iki tarafta da silip yeni kodu okut.

iPhone çevrimdışı olduğunda Linux otomatik olarak doğrudan Bluetooth kullanımına döner. **Bileklik → Bluetooth** üzerinden doğrudan eşleştirme ve eşitleme kullanılabilir. Wi-Fi oturumu Linux eşleşmesini veya anahtarlarını silmez.

Her iki uygulamayı da güncelle. Eski QR kodları geçersizdir. TCP 53317 kullanılır. Ev ağındaki IPA hizmeti varsa şifreli verileri yerel oturuma iletir. Oturum kodunu gizli tut. Yerel aktarım AES-256-GCM kullanır. HiChain anahtarları, Apple Sağlık içe aktarımları ve yedek anahtarları aktarılmaz. Fiziksel cihaz doğrulaması bekleniyor.

## Bilekliğini kişiselleştir

Alarm kurmak, adım hedefini değiştirmek veya sağlık takibini ayarlamak için **Bileklik** sekmesinde ilgili satırı genişlet. Bağlantı açıkken arama, eşleştirme ve sıfırlama sonrası etkinleştirme düğmeleri devre dışıdır.

| Hava durumu | Kadranlar |
| :--- | :--- |
| <img src="docs/weather-tr.png" width="340" alt="İzmir için 12 °C sıcaklık, rüzgâr ve gün batımı bilgileri"> | <img src="docs/watchface-tr.png" width="340" alt="Gece kadranının önizlemesi ve Yükle ve etkinleştir düğmesi"> |
| **Bileklik → Hava durumu → Şehir seç** ile arama metnin veya seçtiğin konumun koordinatları [Open-Meteo](https://open-meteo.com/) hizmetine gönderilir. Tahminler açılışta, tam eşitlemede ve uygulama açıkken 30 dakikada bir yenilenir. | Eşitlemeden sonra **Kadranlar → .hwt seç…** ile güvendiğin bir Band 10 dosyasını (194 × 368) aç. Önizlemeyi kontrol edip **Yükle ve etkinleştir** düğmesine bas. Aktarım boyunca bilekliği yakında tut. |

**Kadranlar → Kadran mağazası → Keşfet** bölümünde seçtiğin site tarayıcıda açılır. [4PDA](https://4pda.to/forum/index.php?showtopic=1025248&st=560) topluluk dosyaları sunar. [GoTo.WF](https://goto.wf/band6) kurulum için Huawei Health kullanır. [Amazfit Watch Faces](https://amazfitwatchfaces.com/h-band-6/fresh) ve [HHBand6](https://t.me/s/HHBand6) eski Band 6 tasarımlarını listeler. Kurmadan önce Band 10 uyumluluğunu kontrol et. Bazı siteler üyelik veya ödeme isteyebilir.

Güvendiğin 194 × 368 `.hwt` dosyasını önizlemek için mağazaya sürükle veya **.hwt aç…** düğmesine bas. Kurulum için mağazayı açmadan önce bilekliği eşitle. Dışarıdan açılan dosyalarda yalnızca paket ve ekran bilgileri denetlenir.

Kadran yükleme deneyseldir. Terminal kadranı gerçek bir Band 10’da yüklenip etkinleştirildi. Bileklik başka paketleri reddedebilir. Uyumluluk doğrulanamazsa yalnızca önizleme açılır. Yükleme onayı gelmezse yeniden denemeden önce listeyi yenile. Uygulama yer açmak için kadran silmez.

### Masaüstünden ve bileğinden kontrol et

- **Masaüstü paneli** — İlk açılışta **Sistem tepsisi** veya **Simge gösterme** seçeneklerinden birini seç. Quickshell kullanan Omarchy’de üst çubuk seçeneği de var. **Ayarlar → Masaüstü paneli** anahtarını aç veya kapat, ardından **Kaydet** düğmesine bas. Omarchy’de simgenin üst çubukta mı yoksa sistem tepsisinde mi görüneceğini seçebilirsin. Tepsi simgesi açıkken pencereyi kapatmak uygulamayı gizler. Tamamen çıkmak için **Ctrl+Q** kullan.
- **Bildirimler ve müzik** — **Ayarlar** üzerinden bildirim iletmeyi açabilir, bildirimlerini bileğinde görmek istemediğin uygulamaları hariç tutabilirsin. Bağlantı açıkken bileklikten müziği duraklatabilir, parça değiştirebilir ve sesi ayarlayabilirsin.
- **Cihazını bul** — **Bileklik → Bilekliği bul** beş saniyelik uyarı başlatır. Erken bitirmek için **Durdur** düğmesine bas. Bağlantı koparsa uyarıyı bileklikten kapat ve uygulamayı açık bırak. Yeniden bağlanınca durdurmayı tekrar dener. Bileklikteki **Telefonu bul** ise bilgisayarda uyarı verir veya **Ayarlar** bölümünde belirlediğin komutu çalıştırır.

## Geçmişini koru

**Yerel arşiv, CSV ve JSON dosyaları şifresizdir.** Arşive erişim kullanıcı hesabınla sınırlıdır. Pano yöneticileri kopyaladığın uyku özetlerini saklayabilir.

| Ne yapmak istiyorsun? | İzleyeceğin yol |
| :--- | :--- |
| Apple Sağlık kayıtlarını aktarmak | Apple Sağlık arşivinden `export.xml` dosyasını çıkar. **Arşiv → Apple Sağlık XML içe aktar** ile bu dosyayı seç. Yalnızca Huawei kayıtları alınır. Tekrar içe aktardığında aynı kayıtlar atlanır. |
| Geçmişi başka bilgisayara taşımak | **Arşiv** bölümünde en az 12 karakterlik ayrı bir parolayla şifreli `.bandvault` yedeği oluştur. Parolayı güvenli bir yerde sakla. Geri yükleme kayıtları birleştirir, çakışma olursa yerel değerleri korur. |
| Fabrika ayarlarına dönüşe hazırlanmak | **Bileklik → Bileklik yedeği → Ayarları yedekle** ile yedek al. Doğrulamayı bekle ve mevcut sistem anahtarlığını koru. Yedek, eşitlenmiş geçmişi ve onaylanmış ayarları içerir. |

<details>
<summary>Sıfırlanmış bilekliği yeniden etkinleştirme</summary>

Bileklikte QR kurulum ekranı açıkken Linux üzerinden eşleştir. **Bileklik → Bileklik yedeği → Sıfırlama sonrası etkinleştir** yolunu izle. Onay vermeden önce cihaz bildirimlerini oku. **Sıfırdan etkinleştir** ile başla veya **Etkinleştir ve yedekten geri yükle…** ile `Band-*.bandvault` dosyanı seç.

Desteklenen ayarlar, profil, adım hedefi, eksik etkinlik alarmları ve hâlâ yüklüyse seçili kadran geri gelir. Özel kadran dosyaları ve eşitlenmemiş veriler kurtarılamaz. Kayıtları birleştirmek için **Arşiv → Yerel bileklik yedeğinden geçmişi getir** seçeneğini kullan.

</details>

## İleride eklenmesi düşünülen özellikler

### Hava durumu, ay evresi ve gelgit bilgileri

- Huawei Band 10'un eksiksiz hava durumu, ay bilgileri (`0F/08` + `01/05` + `18/07` üzerinden ay ışığı yüzdesi ve ay döngüsü günü), kıyı gelgiti (`0F/0B`) ve CN/Global hava durumu simge kodu protokolü [docs/weather-protocol.md](docs/weather-protocol.md) dosyasında belgelendi ve iOS uygulamasında (`Beta 53`) gerçek Band 10 üzerinde doğrulandı.
- Kıyı gelgitleri (`0F/0B`), `18/07` şehir koordinatları ve eksiksiz CN/Global hava durumu simge tablosunu Linux masaüstü uygulamasına da taşımak.
- Not: Band 10 genişletilmiş yetenek biti `192`'yi kapalı (`false`) bildirdiği için hissedilen sıcaklık, nem ve hava uyarıları bilekliğin yerleşik hava ekranında donanım/yazılım olarak desteklenmiyor.

## Sorun giderme

- **Bluetooth bağlı ama eşitleme başarısız.** Anahtarlığın kilidini açıp tekrar eşitle. Uygulama reddedilen oturumu kayıtlı anahtarla yenileyebilir. Telefon simgesi gri kalsa da bağlantı çalışabilir. Bu kontrol için sıfırlama gerekmez.
- **Bir veri türü eksik.** Başarıyla alınan kayıtlar korunur. **Bileklik → Tek bir veri türünü eşitle → Seçileni eşitle** ile saati ve hava durumunu değiştirmeden tekrar dene. Aktivite son 24 saati, temel uyku 48 saati, TruSleep ve stres 7 günü, antrenmanlar 30 günü kapsar.
- **Bir ayar görünmüyor.** Kullanılabilir komutlar bileklik yazılımına bağlıdır. Test edilen cihazda Rahatsız Etme ve akıllı alarm desteklenmedi. Bluetooth kapatıldığında bağlantı kopma titreşimi çalışmadı.

## Teknik bilgiler

### Kaynaktan derleme

Rust 1.99.1 ([mise.toml](mise.toml)), C derleyicisi, pkg-config, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ ve D-Bus gerekir. Eşleştirme için `secret-tool` ve kilidi açık bir Secret Service anahtarlığı, hava durumu için `curl` kullanılır.

Rust kurulu bir Arch Linux veya Omarchy sisteminde şu komutları çalıştırabilirsin.

```sh
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Arch paketi için proje dizininde `cd packaging && makepkg -si` çalıştır. Debian veya Ubuntu’da `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode` paketlerini kur. Fedora’da geliştirme paketleri arasında `gtk4-devel libadwaita-devel dbus-devel openssl-devel` bulunur.

<details>
<summary>İndirilen dosyaları doğrulama ve masaüstü desteği</summary>

İstediğin paketleri ve `SHA256SUMS` dosyasını aynı sürümden aynı dizine indirip `sha256sum -c --ignore-missing SHA256SUMS` çalıştır. İndirdiğin her dosyanın doğrulandığını kontrol et. [iPhone IPA dosyasını](ios/README.md) kurmadan önce imzala. Ubuntu’da `sudo apt install ./huawei-band-linux_*_amd64.deb` ile kurabilirsin. Taşınabilir arşiv için uyumlu sistem kütüphaneleri gerekir.

Tepsi simgesi GNOME’da AppIndicator, KDE Plasma’da StatusNotifierItem desteği gerektirir. Müzik kontrolü MPRIS, sistem sesi PipeWire (`wpctl`) kullanır. Parça değiştirme desteği oynatıcıya bağlıdır.

Omarchy’de üst çubuğu açmadan önce taşınabilir uygulamayı kalıcı konumuna taşı. Kaynaktan kurmak için uygulamadan çıkıp `./omarchy/install.sh` çalıştır. Yalnızca paneli güncellemek için `./omarchy/update-panel.sh` kullan. Panel uygulamayı arka planda başlatır ve `$XDG_RUNTIME_DIR` altındaki kullanıcıya özel özeti okur. Arka planda çalışmayı durdurmak için panel simgesini kaldırıp uygulamadan çık.

</details>

<details>
<summary>Yerel dosyalar ve çevrimdışı hava durumu</summary>

SQLite arşivinin varsayılan yolu `~/.local/share/huawei-band-linux/health.sqlite`. Taşınabilir yedekler SQLCipher ile şifrelenir. Otomatik yedek parolaları ve eşleştirme anahtarları sistem anahtarlığında tutulur. Tercihler `$XDG_CONFIG_HOME/huawei-band-linux/` altında (genellikle `~/.config/huawei-band-linux/`) `language` ve `settings.json` dosyalarında saklanır.

Şehir seçmediysen veritabanının yanına `weather.json` koyabilirsin. Örnek değerleri ve zamanı güncel gözlemlerle değiştir.

```json
{
  "location": "Istanbul",
  "current_c": 9,
  "low_c": 6,
  "high_c": 11,
  "condition": "cloudy",
  "observed_at": "2026-12-12T10:00:00+03:00"
}
```

Geçerli hava koşulları `clear`, `partly_cloudy`, `cloudy`, `rain`, `thunderstorm`, `snow` ve `fog`. Günlük en düşük ve en yüksek sıcaklıklar isteğe bağlıdır.

</details>

### Geliştirme

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
node omarchy/model.test.cjs
./ios/tests/run.sh
# Linux
cargo test --locked companion::tests::swift_rust_loopback -- --exact --ignored
```

[CI](.github/workflows/ci.yml) her PR’da ve `dev` ile `main` dallarına gönderimlerde çalışır. Gizli bilgi ve Rust güvenlik taramalarını, iki dilde testleri, Omarchy ve çevrimdışı protokol testlerini, Rust–Swift yerel bağlantı testini ve Xcode ile iPhone derlemesini kapsar. Zorunlu `linux` kontrolü bütün işlerin geçmesini bekler.

Başarılı Actions çalışmasından `linux-x86_64` (Ubuntu paketi ve tar arşivi) ile `iphone-unsigned` (IPA) çıktılarını indir. Her birini ayrı dizine çıkar ve her dizinde `sha256sum -c SHA256SUMS` çalıştır. IPA’yı kurmadan önce kendin imzala. `main` dalında CI başarılı olunca [yayımlama iş akışı](.github/workflows/release.yml) her yeni Cargo sürümünü etiketler ve iki Linux paketi, imzasız iPhone IPA dosyası ve ortak SHA-256 listesini yayımlar. Mevcut sürümler korunur. Veri güvenliği ve özel bildirim için [güvenlik belgesine](SECURITY.md) bak.

Varsayılan testler örnek veriler kullanır. Donanım kontrolü için uygulamayı kapat ve tek bir eşleşmiş bileklikle `cargo test --locked paired_band_status -- --ignored --nocapture` çalıştır. Donanım testlerini tek tek çalıştır. Bazıları ayarları değiştirir veya uyarı başlatır. Hata bildirimlerinden sağlık verilerini, cihaz kimliklerini ve anahtarları çıkar.

[AGPL-3.0-or-later](LICENSE) · [Protokol kaynakları ve katkılar](NOTICE)
