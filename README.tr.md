# Huawei Band 10 Linux

Rust ve GTK 4 ile geliştirilen, verileri yerel diskte tutan bir Linux masaüstü uygulaması. Yerel arşiv parolasız SQLite kullanır. Uygulama yalnızca otomatik hava durumu için Open-Meteo'ya bağlanır. Düşük bellek kullanımı için varsayılan GTK çizicisi Cairo’dur. Sisteminde başka bir çizici tercih edersen uygulamayı `GSK_RENDERER` ortam değişkeniyle başlatabilirsin.

[English](README.md) · Türkçe

Uygulama İngilizce açılır. Sağ üstteki dişliden (**Settings / Ayarlar**) uygulama dilini (değişince yeniden başlar), görünüm temasını (Sistem / Açık / Koyu), periyodik otomatik sağlık eşitlemesini (Kapalı / 15 / 30 / 60 dk), Linux masaüstü bildirimlerini bilekliğe otomatik iletmeyi (yoksayılan uygulama filtresiyle) ve bileklikten **Telefonu bul** basıldığında çalıştırılacak isteğe bağlı özel komutu/uygulamayı ayarlayabilirsin. Tercihler `$XDG_CONFIG_HOME/huawei-band-linux/` altında saklanır. Bilekliğin kendi dili ayrı ayarlanır.

## Bugün

**Nabız** veya **Stres** kartına tıklayınca canlı ölçüm başlar. Tekrar tıklayarak ölçümü durdurabilir veya sıradaki isteği iptal edebilirsin. Diğer kartlara tıklayınca **Sağlık** sekmesinde varsa ilgili grafik açılır. Bileklik görseline tıklayarak **Bileklik** ayarlarına geçebilirsin. Pil yüzdesi tam eşitleme sırasında alınan son başarılı okumayı gösterir. Çizgi, ölçüm bulunmadığı anlamına gelir. **Antrenmanlar** ve **Sağlık** aynı tarih aralığını kullanır.

Bir antrenmana tıklayarak aynı kaynağın o sırada kaydettiği nabız ve SpO₂ değerlerini inceleyebilirsin. Grafikler dakika ortalamalarını gösterir. Eksik ölçümler boş kalır. Antrenman eşitlemesi özeti getirir. Grafikler için aktivite verilerini de son 24 saat içinde eşitle. [Örnek antrenman](docs/workout-tr.png)

**Bileklik** sekmesinde ayrıntıları görmek için oklu satırları aç. Alarmlar, hava durumu ve kadranlar **Hızlı işlemler** altında. Sağlık takibi, uyarılar, ekran, dil ve profil seçenekleri **Bileklik ayarları** altında. [Örnek Bileklik sekmesi](docs/band-tr.png)

Bağlıyken **Ara**, **HiChain ile eşleştir** ve **Sıfırlama sonrası etkinleştir** devre dışı kalır. **Hava durumu** satırında şehir, sıcaklık ve hava koşulu görünür. Günün sıcaklık aralığı, nem, rüzgâr ve diğer ayrıntılar için satırı aç. [Örnek hava durumu](docs/weather-tr.png)

**Sağlık → Toplam uyku** grafiğinde her günün sütunu hafif uyku, derin uyku, REM ve şekerleme sürelerine göre renklendirilir. Evre sürelerini görmek için imleci günün üzerine getir. Uyanık süre ayrıca gösterilir ve toplama eklenmez. [Örnek grafikler](docs/sleep-stages-tr.png)

**Uyku evreleri** grafiğinde her renkli bölümün genişliği o evrenin süresini gösterir. Boşluklarda kayıt yoktur. Fareyle grafiğin üzerinde gezinerek veya grafiğe odaklanıp ok tuşlarını kullanarak evreleri inceleyebilirsin. Toplam uykuya varsa şekerleme eklenir, uyanık süre eklenmez. Bugün ekranı her kayıtta ilk uyku evresinden önceki uyanıklığı gizler. Gece yarısından önce başlayan kesintisiz uykunun tamamını gösterir.

Uykudaki ortalama kalp atış hızı (KAH), HRV ve SpO₂ için TruSleep oturum ortalamaları uyku süresine göre ağırlıklandırılır. Bileklik KAH veya SpO₂ ortalamasını vermediğinde uyku sırasında kaydedilen ölçümler kullanılır. Kaynağı görmek için değerin üzerinde bekle. Kaydı olmayan evreler ve hesaplanamayan ortalamalar gizlenir. TruSleep özetlerinde `4294967295` eksik veri olarak değerlendirilir. “Referansa göre HRV” alanı, birimi doğrulanana kadar ham değer olarak gösterilir.

[Örnek verilerle koyu tema önizlemesi](docs/today-tr.png) · [İngilizce açık tema önizlemesi](docs/today-en.png) · [Örnek verilerle Omarchy paneli](docs/panel-tr.png)

## İndir

[GitHub Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) sayfasından Ubuntu 24.04 amd64 için DEB paketini veya Linux x86_64 için tar.gz arşivini indirebilirsin. Arşiv uyumlu sistem kitaplıkları gerektirir. İki paketi ve SHA256SUMS dosyasını aynı dizine indirirsen `sha256sum -c SHA256SUMS` ile doğrulayabilirsin.

## Kurulum

Omarchy ve Arch Linux üzerinde BlueZ, GTK 4, libadwaita, libsecret ve OpenSSL gerekir. Secret Service sağlayıcısı olarak GNOME Keyring veya KWallet kullanabilirsin. BlueZ çalışıyor olmalı.

```bash
mise exec rust@1.99.1 -- cargo run --release --locked
```

Rust 1.99.1 veya daha yeni bir sürüm zaten etkinse doğrudan `cargo run --release --locked` kullanabilirsin. Arch Paketini packaging klasöründe `makepkg` ile oluşturabilirsin. Paket `huawei-band-linux` komutunu ve masaüstü menüsü girdisini sağlar.

Debian ve Ubuntu'da geliştirme için güncel Rust, bir C derleyicisi, `pkg-config`, `libgtk-4-dev` (GTK 4.10+), `libadwaita-1-dev` (1.5+), `libdbus-1-dev` ve `libssl-dev` kullan. Çalışma sırasında `bluez` ve `libsecret-tools` gerekir. Fedora'da karşılıkları `gtk4-devel`, `libadwaita-devel`, `dbus-devel` ve `openssl-devel` paketleridir. Sistem anahtarlığı için `secret-tool` komutunu sağlayan libsecret paketini yükle.

## Masaüstü paneli

[Bileklik bağlı değilken küçük panelin görünümü](docs/tray-tr.png)

Uygulamayı ilk açtığında **Sistem tepsisi** veya **Simge gösterme** seçeneğini seç. Tercihini **Ayarlar → Masaüstü paneli** üzerinden değiştirebilirsin. Simgenin konumunu masaüstü belirler. Ubuntu ve diğer GNOME oturumlarında AppIndicator desteği, KDE Plasma ve diğer masaüstlerinde StatusNotifierItem uyumlu bir tepsi gerekir. Tepsiye kayıt başarısız olursa ana pencere normal şekilde kapanır.

Simgeye tıkla veya menüden **Bileklik paneli** seçeneğini aç. Küçük pencerede pil düzeyini ve bağlantıyı görebilir, nabız ve stres ölçebilirsin. SpO₂, uyku, adım ve aktif enerji yalnızca bilgi amaçlıdır. Kayıt tarihini görmek için imleci değerin üzerinde tut. Menüden ana uygulamayı açabilir, tümünü eşitleyebilir veya çıkabilirsin. Tepsi etkinken ana pencereyi kapatmak uygulamayı gizler. Ctrl+Q uygulamadan çıkar. Tepsi seçimi oturum açılışına uygulama eklemez.

## Omarchy üst çubuğu

Quickshell kullanan Omarchy’de ilk açılışta ayrıca **Omarchy çubuğu** seçeneği sunulur. Eklenti uygulamaya dahildir. Taşınabilir dosyayı önce kalıcı konumuna taşı. Kaynak koddan kurmak için açık uygulamayı Ctrl+Q ile kapatıp proje dizininde `./omarchy/install.sh` çalıştır. Betik uygulamayı `~/.local/bin` altına kurar ve açar. Omarchy çubuğunu seçersen sağ tarafa, varsa FreeBuds simgesinin yanına bir bileklik simgesi eklenir. Eklenti uygulamayı arka planda başlatır ve mevcut otomatik eşitleme ayarını kullanır. Mevcut panel algılanırsa ikinci simge eklenmez.

Yalnızca panel değişikliklerini uygulamayı yeniden derlemeden yüklemek için `./omarchy/update-panel.sh` çalıştır. Quickshell’in güncel dosyaları yüklemesi için her sürüm ayrı bir bileşen yolu kullanır.

- Bileklik simgesine tıklayınca son eşitlemedeki pil düzeyi ve altı renkli kart görünür. Panelde hafif uyku, derin uyku, REM, uyanıklık ve şekerleme süreleri yer alır. Günlük toplam şekerlemeyi içerir, uyanık süreyi dışarıda tutar. Paneldeki renkli çubuk, her evrenin kayıtlı süre içindeki payını gösterir. Kayıt bulunmayan evreler çizgiyle gösterilir. Bağlantı kesildiğinde sol üstteki nokta kırmızıya döner. Sağ üstteki ok uygulamayı açar.
- **Bugün → Uyku özetini kopyala** ile evrelerin başlangıç ve bitiş saatlerini, sürelerini ve her evredeki kayıtları zaman sırasıyla alabilirsin. KAH, SpO₂ ve diğer ölçümler kendi kayıt saatleriyle listelenir. TruSleep oturum ortalamaları ve uyku puanı ayrı gösterilir. Tekil HRV ölçümü yoksa ortalama HRV dakikalara dağıtılmaz. Birimi doğrulanmamış cihaz alanları ham değer olarak işaretlenir. “Kopyalandı” yazısı son tıklamadan üç saniye sonra kaybolur. Sağlık verileri pano geçmişinde kalabilir.
- Kalbe tıklayınca nabız, beyin simgesine tıklayınca stres ölçülür. Tekrar tıklayarak durdurabilir veya sıradaki isteği iptal edebilirsin.
- SpO₂, uyku, adım ve aktif kalori kartları son eşitlenen verileri gösterir. Bu kartlara tıklamak eşitleme başlatmaz.
- Bileklik simgesine sağ tıklayınca uygulama açılır. Adım ve kalori bugünün toplamıdır. Diğer değerler son yedi gün içinde kayıt bulunan en güncel güne aittir. Çizgi, kayıt bulunmadığını gösterir.

Uygulama çalışırken yalnızca kısa bir özet ve işlem durumu `$XDG_RUNTIME_DIR` altında kullanıcıya özel bir dosyada paylaşılır. Ölçümler panel açıldığında görünür. Arka planda çalışmayı sonlandırmak için Omarchy çubuğu ayarlarından bileklik simgesini kaldırıp uygulamadan çık.

## Arşiv ve yedekler

1. **Arşiv** sayfasında iPhone Sağlık uygulamasından aldığın dışa aktarımın içindeki `export.xml` dosyasını seç. Uygulama kaynak adı veya cihaz bilgisinde Huawei geçen kayıtları alır. Aynı arşivi tekrar aktarmak eş kayıtları çoğaltmaz.
2. Yerel sağlık arşivi parola gerektirmez. Önceki şifreli arşiv varsa uygulama ilk açılışta sistem anahtarlığındaki eski anahtarla kayıtları taşır. Anahtar bulunamazsa yalnızca geçiş için eski parolayı ister.
3. Ayrı ve en az 12 karakterli bir yedek parolası seç. Otomatik yedek için yerel bir klasör seçtiğinde parola sistem anahtarlığında saklanır. Arşiv açıldığında, eşitleme veya içe aktarma sonrasında yeni ya da düzeltilmiş kayıt varsa günde bir otomatik yedek alınır. Anahtarlık kullanmadan elle yedek alabilirsin.
4. Diğer Linux bilgisayarda uygulamayı kur. **Şifreli yedekten kayıtları getir** ile `.bandvault` dosyasını aç ve yedek parolasını gir. Geri yükleme kayıtları mevcut arşivle birleştirir. Aynı bileklik ölçümünün değeri farklıysa bilgisayardaki değer korunur.
5. CSV ve JSON dışa aktarımları şifresizdir. Yedeklemek veya taşımak için `.bandvault` dosyasını kullan.

Veritabanı `$XDG_DATA_HOME/huawei-band-linux/health.sqlite` altında durur. `XDG_DATA_HOME` tanımsızsa `~/.local/share` kullanılır. Yerel anahtarlık kaybolduğunda arşivi bağımsız bir yedeğin parolasıyla geri yükleyebilirsin.

## Fabrika ayarlarına dönmeden önce

**Bileklik → Bileklik yedeği → Ayarları yedekle** seçeneğine bas ve doğrulamanın bitmesini bekle. Uygulama bilekliği eşitler ve veri klasöründe şifreli bir `Band-*.bandvault` dosyası oluşturur. Bu yedeği açmak için aynı sistem anahtarlığı gerekir. Sağlık geçmişini başka bilgisayara taşımak için **Arşiv** sayfasından ayrıca parolalı yedek al.

Bilekliği sıfırlayıp dil seçimini yaptıktan sonra (QR kurulum ekranındayken) önce Linux Bluetooth ayarlarından eşleştir. Ardından **Bileklik → Bileklik yedeği → Sıfırlama sonrası etkinleştir** (veya **HiChain ile eşleştir → Sıfırlama sonrası eşleştir**) seçeneğini kullan. Bu işlem eski anahtarı atlayıp yeni HiChain eşleştirmesi ister, saati ve ilk cihaz/servis sorgularını gönderir, her bağlantıda Huawei hesabı kullanılmadığını bildirir (hesap değişikliğini asla onaylamaz) ve açık onayınla Huawei’nin üç cihaz beyanının kabulünü bir kez ileterek bilekliğin QR ekranından çıkıp kadranı açmasını ve mavi bağlantı simgesini göstermesini sağlar. Bu pencerede **Sıfırdan etkinleştir** seçeneğiyle temiz kurulum yapabilir ya da **Etkinleştir ve yedekten geri yükle…** ile kayıtlı bir `Band-*.bandvault` dosyasındaki desteklenen ayarları, profili, hedefi, eksik etkinlik alarmlarını ve hâlâ yüklüyse seçili kadranı tek seferde geri yükleyebilirsin. İstersen **Ayarları içe aktar** düğmesini daha sonra tek başına da kullanabilirsin. Uygulama ayarlar için son onaylı değerleri kullanır; alarmları ve kadran seçimini bileklikten okur. Özel kadran dosyaları, kaydedilmemiş tercihler ve eşitlenmemiş veriler geri getirilemez. **Arşiv → Yerel bileklik yedeğinden geçmişi getir** kayıtları bilgisayardaki arşivle birleştirir.

## Uyumluluk

| Özellik | Durum |
|---|---|
| Apple Sağlık XML dosyası ve Huawei kayıtlarının içe aktarılması | Uygulandı |
| Sağlık geçmişi, günlük adım grafiği, antrenman listesi, CSV ve JSON | Uygulandı |
| Parolasız SQLite arşivi, ayrı parolalı SQLCipher yedek ve birleştirerek geri yükleme | Uygulandı |
| BlueZ üzerinden Band 10 keşfi, GATT yazılım bilgisi ve Huawei bağlantı parametreleri | Omarchy ve gerçek Band 10 ile doğrulandı |
| Huawei pil sorgusu | Omarchy ve HiChain ile eşleştirilmiş gerçek Band 10 üzerinde doğrulandı |
| Hesapsız HiChain eşleştirmesi ve yeniden bağlantı | Gerçek Band 10 ile kullanıcı onayı ve kayıtlı anahtarla yeniden bağlantı doğrulandı |
| Son 24 saatin aktivite örnekleri | Gerçek Band 10 ile doğrulandı. Cihazın raporladığı adım, kalori, mesafe, nabız, dinlenme nabzı ve SpO₂ |
| Son 48 saatin temel uyku aralıkları | Gerçek Band 10 ile doğrulandı. Cihaz bildirirse hafif ve derin uyku |
| TruSleep ayrıntıları, stres, duygu durumu, HRV ve antrenman eşitleme | Uygulandı |
| Alarmlar ve ölçüm ayarları | Etkinleştirme, ekleme, düzenleme, silme ve ölçüm anahtarları |
| Kadranlar | Yerel .hwt önizleme ve deneysel yükleme, etkinleştirme ve etkin olmayan özel kadranları silme |
| Hava durumu | Açılışta, şehir seçiminden sonra ve elle eşitlemede anlık, hissedilen, nem, rüzgâr, UV, yağış olasılığı, saatlik/günlük tahmin ve güneş/ay bilgileri |
| Bilekliği bul ve bilgisayarı bul | Gerçek Band 10 başlatma ve durdurma komutlarını kabul etti; bileklikten gelen "Telefonu bul" uyarısı bilgisayarda bildirim ve uyarı penceresi gösterir |
| Bildirim | Elle gönderme gerçek Band 10 ile doğrulandı; Ayarlar'dan D-Bus üzerinden otomatik masaüstü bildirim iletme ve uygulama filtresi açılabilir |
| Nabız ve stres ölçümü | Canlı nabız donanımda doğrulandı; ~40 saniyelik canlı HRV stres ölçümü ve bileklik stres kalibrasyonu (`0x20/0x09`) eklendi |
| Ekran, bileklik, profil ve nabız bölgeleri | Bilek seçimi, saat/tarih biçimi, çevirme/kopma/takılı değilken susturma, boy/kilo/doğum/cinsiyet, adım hedefi ve nabız bölgeleri/uyarı eşiği (komut desteğine bağlı) |

Önce Band 10’u Omarchy Bluetooth menüsünden eşleştir. İlk kurulumda **Bileklik → HiChain ile eşleştir** düğmesini kullan ve bileklikteki onayı kabul et. HiChain anahtarı sistem anahtarlığında saklanır. Uygulama sonraki açılışlarda eşleşmiş bilekliği bulunca sağlığı, saati, alarmları ve kadranları otomatik eşitler. Elle yenilemek için **Bileklik → Tümünü eşitle** düğmesini kullan. **Sağlık** sekmesinde bileklikten gelen adımlar ve Apple Sağlık arşivindeki adımlar ayrı grafiklerde gösterilir.

**Bileklik → Tek bir veri türünü eşitle → Seçileni eşitle** ile yalnızca aktivite (24 saat), temel uyku (48 saat), TruSleep (7 gün), stres (7 gün) veya antrenmanları (30 gün) aktarabilirsin. Bu işlem saat ve hava durumunu değiştirmez. Toplu eşitleme yarıda kesilirse tamamlanmış kategoriler kaydedilir.

Bluetooth bağlıyken bileklik şifreli HiChain oturumunu reddedebilir. Uygulama oturumu 35 saniye sonra bir kez ve sonraki işlemlerden önce kontrol eder. Bileklik oturumu reddederse uygulama sonraki işlemde kayıtlı anahtarla oturumu yeniler. Bağlantı kesilirse uygulama yeniden bağlanmayı dener. **Bileklik** sayfasında durumu görebilirsin. Kopma uyarısı daha önce açıldıysa yeniden bağlantıdaki toplu eşitlemenin ardından ayar tekrar gönderilir. Daha önce Huawei Health ile eşleşmiş bileklikte simge gri kalabilir; fabrika sıfırlaması sonrası bu uygulamayla etkinleştirilen Band 10’da bağlantı simgesi maviye döner.

**Sağlık** başlangıçta son yedi günü gösterir. Grafik üzerinde gezinerek bir güne ait değeri inceleyebilir veya **Değerleri listele** bölümünü açabilirsin. Bugün filtresinde adımlar ve ölçümler saatlik, uyku günlük gösterilir. Boşluklar veri olmayan zamanlardır.

**Bugün** sekmesi bileklikten alınan adımları, hedef ilerlemesini, son ölçümleri, o güne düşen uykuyu ve antrenman sayısını gösterir. **Bileklik → Profil ve hedef** bölümünde adım hedefini kişisel bilgileri göndermeden değiştirebilirsin. **Sağlık** sekmesinde dinlenme nabzı ve SpO₂ için günlük ortalamalar da bulunur. Sağlık grafiklerinde uyku süreleri gece yarısında günlere ayrılır. Çakışan sürelerde TruSleep önceliklidir. Uyanık ve bilinmeyen evreler toplam uyku süresine eklenmez.

**Bileklik → Alarmlar** bölümünde alarm ekleyebilir, silebilir veya adını, saatini ve tekrar günlerini düzenleyebilirsin. Gün seçilmezse alarm bir kez çalar.

**Bileklik → Bilekliği bul → Bul** uyarıyı başlatır. Beş saniye sonra uygulama durdurma komutunu gönderir. Erken kapatmak veya durdurmayı tekrar denemek için **Durdur** düğmesine bas. Bağlantı koparsa durdurma gecikebilir. Uyarı devam ederse bileklikten kapat. Uygulamayı açık tutarsan bağlantı geri geldiğinde durdurma işlemini yeniden dener.

Bileklik bağlıyken PC'deki MPRIS destekli oynatıcıyı (oynat/duraklat, destekliyorsa sonraki/önceki) ve PipeWire (`wpctl`) üzerinden sistem sesini **manuel oturum başlatmadan** doğrudan bileklikteki Müzik ekranından yönetebilirsin. **Bileklik → Müzik kontrolü** altındaki isteğe bağlı alanlar yalnızca elle deneme parçası göndermek içindir.

**Bugün → Nabız** kartı tek seferlik canlı nabız ölçümü yapar. **Stres** kartı ise bileklik takılı ve hareketsizken ~40 saniye boyunca RRI/HRV verisi toplayarak stres puanını (1–99) hesaplar, Sağlık arşivine kaydeder ve bilekliğin stres kalibrasyonunu (`0x20/0x09`) günceller. Aynı karta tekrar tıklayarak ölçümü erken sonlandırabilirsin.

Eşitlemeden sonra **Kadranlar → .hwt seç…** yoluyla güvendiğin bir Band 10 dosyası (194 × 368) seç. Uygulama paketi ve ekran bilgisini yerel olarak denetler, varsa kapak görselini gösterir. [Örnek önizleme](docs/watchface-tr.png). Bilekliğin ekranı, dosya türü veya yüklü kadran listesi doğrulanamazsa yalnızca önizleme yapılabilir.

**Yükle ve etkinleştir** düğmesine bas ve bilekliği yakında tut. Uygulama kadranı yeni bir adla gönderir ve listede etkin olduğunu doğrular. Yükleme deneysel, gerçek cihazda henüz doğrulanmadı. Bileklik yazılımı uygun görünen bir paketi reddedebilir. Onay alınamazsa tekrar denemeden önce listeyi yenile. Uygulama yer açmak için kadran silmez. Etkin olmayan özel kadranları bu sekmeden kendin silebilirsin.

**Bileklik → Ekran ve dil → Bileklik dili** bölümünde menü dilini ve ölçü birimini seçip **Uygula** düğmesine bas. Bu bölüm dil komutunu destekleyen bilekliklerde görünür.

**Bileklik → Sağlık takibi** ve **Hareketler ve uyarılar** altındaki anahtarlar uygulamanın bilekliğe gönderdiği son onaylı ayarı gösterir. İlk kullanımda açma veya kapatma tercihini seçebilirsin.

### Otomatik hava durumu

**Bileklik → Hava durumu → Şehir seç** bölümünde şehri ara ve sonuçlardan seç. Yeni şehrin tahmini bilgisayarda görünür. Bileklik ekranındaki değişiklik gecikebildiği için uygulama aynı tahmini kısa aralıklarla üç kez gönderir. Yeni bir şehir seçersen önceki şehrin bekleyen gönderimleri iptal edilir. Uygulama güncel koşulları, 24 saatlik tahmini ve bugün dahil sekiz günlük tahmini açılışta ve **Tümünü eşitle** işleminde de yeniler. Uygulama açıkken 30 dakikada bir yenileme denenir. Yalnızca hava durumunu göndermek için **Şimdi yenile** düğmesine bas. Bu özellik `curl` kullanır. Hava verisi ve şehir araması [Open-Meteo](https://open-meteo.com/) tarafından sağlanır.

### Yerel hava durumu verisi

Şehir ayarı boşsa uygulama eşitleme sırasında sağlık veritabanının yanındaki `weather.json` dosyasını okur. Varsayılan konum `~/.local/share/huawei-band-linux/weather.json` olur. Bu dosyayı yerel hava durumu kaynağın güncelleyebilir. Örnekteki konumu, sıcaklıkları ve gözlem zamanını kendi verinle doldur.

```json
{
  "location": "İstanbul",
  "current_c": 9,
  "low_c": 6,
  "high_c": 11,
  "condition": "cloudy",
  "observed_at": "2026-12-12T10:00:00+03:00"
}
```

`condition` için `clear`, `partly_cloudy`, `cloudy`, `rain`, `thunderstorm`, `snow` veya `fog` kullanılabilir. Günlük en düşük ve en yüksek sıcaklık alanları isteğe bağlıdır.

## Açık kalan özellikler

| Özellik | Durum |
|---|---|
| Rahatsız etme ve akıllı alarm | Test edilen Band 10 komutları bildirmedi veya yanıtlamadı |
| Canlı müzik | MPRIS oynatıcı kontrolü (oynat/duraklat, oynatıcı destekliyorsa sonraki/önceki) ve PipeWire (`wpctl`) sistem sesi |
| Bağlantı kopma uyarısı | Bluetooth kapatıldığında bileklik son testte titremedi |
| Anlık nabız | Ölçüm başarısız olabiliyor. Bu durumda gösterilen kayıt eski bir örnektir |
| Sürüm denetimi | Proje için yayımlanmış bir sürüm kaynağı gerekiyor |
| Mobil istemci | Ayrı uygulama çalışması |

## Geliştirme

GitHub Actions, main dalı ve çekme isteklerinde biçim, paketleme, Clippy ve her iki dilde testlerden sonra Linux paketlerini oluşturur. Cargo sürümüyle eşleşen bir etiket gönderildiğinde aynı kontrollerin ardından paketler GitHub Releases bölümünde yayımlanır.

`cargo test --locked` şifreli yedeğin doğrulanmasını, yanlış parolayı, bozuk yedeği, XML işleminin geri alınmasını, kayıt tekrarını ve Huawei pil paketi doğrulamasını sınar. Varsayılan testler gerçek cihaza bağlanmaz. Tek bir Band 10 BlueZ ile eşleştirilmişse, yazılım ve Huawei bağlantı parametrelerini canlı olarak sınamak için `cargo test --locked paired_band_status -- --ignored --nocapture` komutunu kullanabilirsin.

Lisans AGPL-3.0-or-later. Protokol kaynakları [NOTICE](NOTICE) dosyasında.
