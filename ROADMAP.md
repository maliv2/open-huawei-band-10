# Band 10 · v1.0.0 yol haritası

**Son güncelleme** 16 Aralık 2026 · **Geliştirme dalı** `dev` · **Kararlı dal** `main`

**Hedef** — Linux, Windows, macOS, Android ve iOS üzerinde Huawei hesabı, Huawei Health veya zorunlu bir sunucu olmadan çalışan bir uygulama. Kullanıcı tek cihazla başlayabilmeli, sonradan başka cihazlar ekleyebilmeli ve her birinde kendi sağlık arşivini çevrimdışı inceleyebilmeli.

**Şu anda** — Faz 1 açık. Mali, Beta 4’te bileklikte GPS bölümüne gelince iPhone’un kayda başladığını, duraklatınca veya bitirince kaydın durmadığını ve rotanın bilgisayarda görünmediğini bildirdi. Beta 8’de Mali kısmi eşitleme, eksik stres ve dinlenme nabzı, hatalı uyku evreleri ve yanıtsız canlı ölçüm bildirdi. Beta 9’da Mali canlı nabız ve stres ölçümünü, uykuyu, antrenman geçmişini ve müzik kontrolünü doğruladı. Duygu sorgusu hata verdi. Mali Beta 11’de otomatik bağlantı ve canlı ölçümleri doğruladı. Beta 13 videosunda otomatik stres hatası başka ekranlara taşınıyor, ayar anahtarları geri dönüyor ve kısayolların arasında oklar görünüyor. Mali Beta 14’te hava durumu ayrıntılarının ve bileklikten yenilemenin eksik olduğunu bildirdi. Beta 22 ile yerel ağ eşitlemesi ve iPhone üzerinden PC kontrolü cihaz doğrulamasına hazır. GPS simgesi, hazır titreşimi ve ileri protokol araştırması beklemede. Cihaz denemelerini Mali kendi zamanında başlatacak. Kabul gelmeden faz kapanmayacak.

| Sıra | Teslim edilecek sonuç | Durum |
| --- | --- | --- |
| 1 | Linux işlevlerini ve arayüzünü iPhone’a uyarlama | Devam ediyor |
| 2 | Beş platformda paylaşılabilecek Rust çekirdeği | Bekliyor |
| 3 | Linux ve iPhone arasında çevrimdışı arşiv ve yerel eşitleme | İlk uygulama hazır |
| 4 | Bağlı cihaz üzerinden diğer cihazlardan kontrol | İlk uygulama hazır |
| 5 | Bağımsız Android uygulaması ve üç cihazlı eşitleme | Bekliyor |
| 6 | Windows ve macOS uygulamaları ve beş platform testi | Bekliyor |
| 7 | İsteğe bağlı, uçtan uca şifreli internet eşitlemesi | Bekliyor |
| 8 | Model uyumluluğu, sürüm adayı ve v1.0.0 | Bekliyor |

## Çalışma düzeni

- Bu dosya ortak plan ve ilerleme kaydıdır. Her turda açık fazı, test sonucunu ve sıradaki tek işi güncelle. Yeni fikirleri bekleyen işler bölümüne yaz. Faz sırasını veya sürüm kapsamını değiştirmeden önce Mali ile kararlaştır.
- Tüm geliştirme mevcut çalışma ağacındaki `dev` dalında ilerler. Linux'a bağımsız yeni özellik eklenmez. Ortak çekirdek, eşitleme ve uyumluluk için gereken Linux değişiklikleri ile hata düzeltmeleri kapsam içindedir.
- **Codex** ilgili adımı uygular, otomatik testleri çalıştırır, kurulabilir test çıktısını veya imzalama gereken paketi hazırlar. Değişen davranışı, beklenen sonucu ve kısa test adımlarını paylaşır.
- **Mali** gerçek cihazda dener. Başarılı, başarısız veya kısmi sonucu bildirir. Hata varsa aynı adım düzeltilir ve tekrar denenir. İlgili cihaz sonucu ve Mali'nin kabulü olmadan faz kapanmaz.
- Beta yerelde kalır. Mali açıkça izin verene kadar push yapılmaz. Geliştirme boyunca `main` korunur. Birleştirme, sürüm etiketi ve yayın yalnızca son kabulden sonra yapılır.
- Cihaz testi sırasında sıfırlama, eşleşme silme, hesap değiştirme veya sözleşme kabulü otomatik yapılmaz. Gerçek anahtarlar, cihaz adresleri, sağlık kayıtları ve koordinatlar test çıktısına veya Git'e girmez.

## Kullanım modeli

Her kurulum kendi arşivini tutar. Bilekliğe doğrudan bağlanan cihaz Bluetooth oturumunu yönetir. Diğer yetkili cihazlar arşiv değişikliklerini eşitler ve gerektiğinde canlı komutlarını bu cihaza iletir. Bir telefonu veya bilgisayarı sürekli açık tutmak geçmişi görüntülemek için gerekli değildir.

```text
                Band 10
                   │ Bluetooth
         Bağlantıyı yöneten cihaz
                   │
        Yetkili cihazlar arasında
       yerel ağ / Bluetooth / internet
          ┌────────┼────────┐
       Linux     Windows   Diğer cihazlar
       arşivi    arşivi    ve arşivleri
```

| Senaryo | Beklenen davranış |
| --- | --- |
| Yalnızca bilgisayar | Bileklik doğrudan bilgisayara bağlanır. Telefon kaydı veya hesabı istenmez. |
| Yalnızca telefon | Eşleşme, antrenmanlar, GPS ve geçmiş telefonda çalışır. |
| Telefon ve birden çok PC | Bileklik telefona bağlı kalır. Yetkili PC'ler aynı geçmişi görür ve komut gönderebilir. |
| Telefon kapalı veya erişilemiyor | PC son eşitleme zamanını ve yerel arşivi gösterir. Canlı işlem kullanılamıyorsa nedenini belirtir. |
| Bir cihaz bir ay sonra açılıyor | Eksik kayıtlar, düzeltmeler ve silmeler aktarılır. Aynı antrenman çoğalmaz. |
| Önce PC, sonra telefon | Önce arşivi yedekle. Telefonu güvenilir cihaz olarak ekle. Doğrudan bağlantı devrinden önce eşleşme riskini göster. |
| Telefondan PC'ye dönüş | Arşive erişmek için yeniden eşleştirme gerekmez. Doğrudan kontrol devrinde önce mevcut bağı serbest bırak ve PC eşleşmesini doğrula. Başarısızsa kullanıcıya seçenek sun. |
| Cihazlar farklı ağlarda | İnternet eşitlemesi açık ve cihazlar erişilebilirse güncelle. Diğer durumda verileri yerelde sakla ve sonraki bağlantıda tamamla. |

[Huawei'nin bağlantı kısıtı](https://consumer.huawei.com/nz/support/content/en-us15933477/) nedeniyle tek etkin bileklik bağlantısı varsayılır. Telefonla eşleştirme sonrası Linux'ta Bluetooth doğrulama hatası gözlendi. Farklı cihazların eşleşme anahtarlarını koruyabildiği henüz doğrulanmadı. Bluetooth veya HiChain anahtarlarını cihazlar arasında kopyalama. Otomatik fiziksel geçişi yalnızca desteklenen cihazlarda etkinleştir.

## Faz 1 — iPhone ve Band 10

### Başlangıç durumu

- [x] Linux'ta hesapsız kurulum, HiChain, sağlık arşivi ve antrenmanlar çalışıyor. [Güncel sürüm](https://github.com/maliv2/open-huawei-band-10/releases/latest).
- [x] iPhone'da doğrudan bağlantı, pil okuma ve müzik kontrolü cihazda denendi.
- [x] Beta 3 ile hesapsız kurulum sonrası mavi telefon simgesi Mali tarafından doğrulandı.
- [ ] Bilekliğin kendi GPS arama simgesini ve ilk konumda hazır titreşimini doğrula.
- [ ] Bileklikten yürüyüş ve koşu başlatma, duraklatma, sürdürme ve bitirme akışını tamamla.
- [ ] Kilitli ekran, uygulamanın arka plana geçmesi, menzil kaybı, yeniden bağlanma ve düşük pil senaryolarını dene.
- [ ] Müzik, bildirim ve gelen aramada desteklenen işlemleri gerçek cihazda tek tek doğrula. İzin reddinde diğer özellikler çalışmalı.
- [ ] Telefon bilekliğe bağlıyken kayıtlı GPS noktalarının Linux'a aktarımını doğrula.

### iPhone özellik envanteri

Beş platform için aynı bölüm adları ve sıra esas alınır. iPhone’da beş alt sekme var. Kadranlar, Bileklik altında yer alıyor. Durumlar yazılım kapsamını gösterir. Donanım doğrulaması ayrı tutulur.

| Linux bölümü | iPhone uygulaması | Açık fark |
| --- | --- | --- |
| Bugün | Pil ve bağlantı, ölçüm kartları, adım hedefi, uyku evreleri, eşitleme, tema ve dil | Masaüstü paneli ve tepsi iOS’a taşınmadı. iOS askıya alırsa eşitleme gecikebilir. |
| Sağlık | Tekil ve toplu okuma, 24 saat aktivite, 48 saat temel uyku, 7 gün TruSleep ve stres, çakışma çözümü, günlük ayrıntı, 7/30/90 gün eğilimleri | Veri çeşitleri ve canlı ölçüm için gerçek ürün yazılımı davranışı doğrulanmadı. Stres tahmini yereldir. |
| Antrenmanlar | 30 gün özetleri, süre, mesafe, tempo, enerji, yük, toparlanma, nabız bölgeleri, nabız ve SpO₂, zaman aralığıyla eşleşen yerel rota | Wi-Fi ile rota aktarımı cihaz doğrulaması bekliyor. |
| Bileklik | HiChain, hesapsız kurulum, saat, Apple Music, ANCS, manuel bildirim, bulma, alarmlar, ekran, dil ve birimler, takip ayarları, profil, hedef, nabız bölgeleri, şehir ve Open-Meteo tahmini | Masaüstü bildirim yakalama, MPRIS ve özel kabuk komutu yok. Canlı stres kalibrasyonu eksik. Hava ayrıntılarının bileklikte görünmesi donanım doğrulaması bekliyor. |
| Kadranlar | Liste, etkinleştirme, etkin olmayan özel kadran silme, .hwt inceleme ve aktarım, kurulum sonrası liste doğrulaması | Cihazda denenmedi. Liste dosya adını gösteriyor. |
| Arşiv | Korumalı yerel dosya, Huawei kaynaklı Apple Sağlık XML alt kümesi, CSV/JSON, elle ve otomatik şifreli yedek, birleştirme, ayrı bileklik ayarları yedeği | Linux SQLite yedeğiyle uyumluluk, eksiksiz profil geri yükleme ve çoklu cihaz eşitlemesi beklemede. |

**Dağıtım** — Yerel geliştirme çıktısı aynı ev ağı profilinde sabit IPA yolundan sunulur. Son başarılı numaralı paket atomik olarak değişir. Dizin, günlükler, sağlık verileri ve anahtarlar paylaşılmaz. Kurulum için iOS imzası gerekir. Önceki IPA’lar saklanır. Git yayını yok.

**iOS Beta 18–19** — Arka plan yenileme isteği, Bluetooth olaylarında süre kontrolü ve kilitliyken hava durumuna öncelik. iOS kesin 15 dakika garantisi vermez. Apple yer adı çözümleme, arka planda en fazla 12 saatlik izinli yaklaşık konum ve Linux’taki 0/2/5 saniye beklemeleriyle üç gönderim eklendi. Eski tahmin sınırı iki saat. Cihaz doğrulaması bekliyor.

**iOS Beta 17** — Onaylı bağlantıda ve 15 dakikada bir tam eşitleme ve hava durumu yenileme. Varsayılan Konumum seçeneği tek seferlik yaklaşık koordinatları Open-Meteo’ya gönderir. Sabit şehir seçeneği önceki şehri hatırlar. Meşgulken veya askıdayken kaçan turlar birleştirilir. Gerçek cihaz doğrulaması bekliyor.

<a id="gps-testi"></a>
### Bileklikten GPS · önceki araştırma, beklemede

**Beta 16 GPS** — Şifreli GPS kapanışı mola ve bitişi ayırmıyor. Beş dakika içinde aynı rotayı sürdürme kaldırıldı. Her yeni kayıt ayrı başlar. Bağlantısı onaylanan bileklikten gelen şifreli konum isteği otomatik kayıt başlatır. Elle başlatma ve tek kullanımlık izin kaldırıldı. Bir dakikadan kısa kayıtlar saklanmaz. Eski kayıtlarda ilk ve son nokta arasındaki süre kullanılır.

Band 10, [açık hava rotası için telefonun konumunu kullanır](https://consumer.huawei.com/lk/support/content/en-us00736738/). Beta 3'te mavi simge görülüyor. Antrenman ekranında GPS simgesi ve titreşim gözlenmedi. Ekrandaki “Yok” ifadesinin anlamı henüz doğrulanmadı.

**Beta 4 araştırması** — Huawei kılavuzu telefon konumunu açıklıyor. Gadgetbridge kaynakları (`DeviceConfig`, `GpsAndTime`, `HuaweiSupportProvider`) simge veya titreşimi açan ayrı bir komutu doğrulamıyor. `01/10` alan `16` istendiğinde yine sıfır dönüyor. Bit 182 varsa `01/3F` bildirimi aynı kaldı. Şifreli `18/02` isteği ve etkin kayıt birlikte varsa `18/01` sorgulanıyor. Geçerli parametre gelince `18/03` ile gönderim deneniyor. “Yok” için çıkarım yapılmadı.

Beta 4 tanılaması komut, yön, göreli süre, şifreleme ve sonuç bilgisini bellekte tutar. İlk 12 ve son 20 satır korunur. Telefonda 30 m veya daha iyi doğruluk ve en fazla 10 saniyelik ilk konum için dokunsal geri bildirim istenir. Bu, bileklik GPS onayı değildir. Aktivite özeti Beta 4’te geçiciydi. Yeni iPhone arşivi bağlantı kesildikten sonra da kullanılabilir.

## Faz 2 — Ortak Rust çekirdeği

- [ ] Önce çalışan Linux ve iOS davranışlarını sentetik paketler ve beklenen sonuçlarla sabitle.
- [ ] Paket çerçeveleme, TLV, CRC, HiChain ve cihaz yeteneklerini Bluetooth taşımasından ayır. Ardından sağlık çözümleme, uyku, antrenman ve GPS hesaplarını taşı.
- [ ] Kayıt modelini, arşiv geçişlerini ve yedeklemeyi ortaklaştır. Eski Linux arşivini ve iOS rota dosyasını kayıpsız içe aktarmayı test et.
- [ ] Rust çekirdeğini mobil ve masaüstü arayüzlerine bağlamak için UniFFI veya platforma uygun FFI ile küçük bir pil okuma ve kayıt çözümleme denemesi yap. Swift tekrarlarını eşdeğerlik sağlandıkça kaldır.
- [ ] Bağlantı, güvenli anahtar deposu, konum, medya ve bildirim erişimini platform katmanında tut. Çekirdek GTK veya BlueZ gerektirmeden test edilebilmeli.

| Platform | Bluetooth | Arayüz yönü |
| --- | --- | --- |
| Linux | BlueZ | Mevcut GTK4 ve Libadwaita |
| iOS | CoreBluetooth | Mevcut SwiftUI |
| Android | BluetoothGatt | Kotlin ve Jetpack Compose |
| Windows | Windows Bluetooth API | WinUI 3 |
| macOS | CoreBluetooth | SwiftUI |

**Kabul** — Linux ve iOS aynı sentetik kayıtlardan aynı sonuçları üretir. Eski arşiv ve şifreli yedek açılır. Mali Linux'ta eşitleme, alarm, kadran, hava durumu, uyku ve canlı ölçümleri, iPhone'da Faz 1 akışını tekrar doğrular.

## Faz 3 — Yerel arşiv ve cihazlar arası eşitleme

**Beta 33** · Sıfırlanmış bileklikte `needsSetup == true` iken otomatik sağlık/hava eşitlemesi başlayıp `Complete account-free setup` düğmesini pasif (gri) bırakıyordu ve `01/08 · 0x000186A4` hatasına yol açıyordu. Kurulum tamamlanmadan otomatik eşitleme ve periyodik pil/müzik sorguları bekletiliyor. Gerçek cihaz doğrulaması bekleniyor.

**Beta 32** · `BandIdentity.save` yalnızca `SecItemAdd` çağırdığı için yeniden eşleştirme sırasında `errSecDuplicateItem` (`Keychain unavailable`) hatası veriyordu. `SecItemUpdate` + bulunmazsa `SecItemAdd` akışı eklendi. Gerçek cihaz doğrulaması bekleniyor.

**Beta 31** · Bileklik sıfırlandıktan sonra iPhone Anahtarlığı'ndaki eski anahtar `01/33` aşamasında reddedildiğinde (`Band session failed · 33`) artık kullanıcı onaylı **Sıfırlanmış bilekliği eşleştir** akışı sunuluyor. Eski anahtar kendiliğinden silinmez, yalnızca bileklikte yeni eşleştirme onaylanınca güncellenir ve hesapsız kurulum adımı yeniden açılır.

**Beta 30** · iOS sistem BLE eşleştirmesini (bond) ve `(i)` bilgi düğmesi / ANCS+AMS paylaşımını tetiklemek için bağlantıda tüm GATT servisleri keşfedilip `FE86` dışındaki okunabilir karakteristikler okunuyor. Apple Music aktif değilken bilekliğe zorla `"Apple Music"` gönderilmesi veya YouTube/Spotify çalarken Apple Music'in uyandırılması kaldırıldı. Gerçek cihaz doğrulaması bekleniyor.

**Beta 29** · `MPVolumeView` SwiftUI arka planından çıkarılıp doğrudan etkin `UIWindow` üzerinde tam boyutla (`240×40`, `alpha = 0.01`) barındırıldı; `MPVolumeSlider` üzerinde tam `touchDown -> setValue -> valueChanged -> touchUpInside` akışı ve başarısızlıkta hedef/gerçek iOS seviyesi teşhisi eklendi. Gerçek cihaz doğrulaması bekleniyor.

**Beta 28** · Mali Beta 27'de ses kısmanın çalıştığını ancak 2 sn sonra sesin ilk seviyeye döndüğünü bildirdi. `MPVolumeView` görünür pencere içinde (`alpha = 0.01`) tutuldu, `MPVolumeSlider` üzerinde `touchUpInside` kaldırılıp ertelenmiş `setValue` + `valueChanged` ve `outputVolume` KVO onayı eklendi. Arama ve müzik eşleştirme anahtarları kaldırılarak `CBConnectPeripheralOptionRequiresANCS: true` her zaman etkinleştirildi (iOS Bluetooth bildirim paylaşımı açıkken native ANCS/AMS desteği için). Gerçek cihaz doğrulaması bekleniyor.

**Beta 27** · Mali Beta 26'da iPhone uygulamasını genel olarak doğruladı ancak bileklikte ses kısma düğmesinin yalnızca ses açmaya basıldıktan sonra komut gönderdiğini bildirdi. `AVAudioSession` `.ambient` + `.mixWithOthers` oturumu ve `outputVolume` KVO gözlemcisi (ayrıca `MPVolumeView` kaydırıcı yedeği) eklenerek bilekliğe `0` yerine gerçek ses seviyesi bildirilmesi sağlandı. Gerçek cihaz doğrulaması bekleniyor.

**Beta 26** · iPhone uygulamasının görünen adı Open Band 10, uygulama klasörü ve çalıştırılabilir dosyası `OpenBand10.app/OpenBand10`. Paket kimliği ve LAN indirme adresi korunur.

**Beta 25** · Mali, Apple Music parça ve oynatma denetimlerini doğruladı. Eksik ses açma/kısma, doğrudan seviye ve bilekliğe 0–15 ses geri bildirimi eklendi. iPhone medya çıkışı için gerçek cihaz doğrulaması bekleniyor.

**Beta 24** · Open Huawei Band 10 (`com.mali.openhuaweiband10`). Linux ve iOS anahtarlıklarında kalıcı Wi-Fi eşleşmesi, açılışta ve ön plana dönüşte eşitleme, 15 dakikalık aktarım ve iOS arka plan fırsatında son günün sağlık kayıtları. Çevrimdışı iPhone doğrudan Bluetooth kullanımını engellemez. PC adresi değişirse yeni QR gerekir. Mali’nin gerçek cihaz doğrulaması bekleniyor.

**Beta 23** · Mali, Beta 22 bağlantısını ve komutların çalıştığını doğruladı. Linux’ta QR alanı bağlantıya ayrıldı. Bugün kartları, tepsi, panel, eşitleme ve Bileklik ayarları açık oturumda iPhone üzerinden çalışır. Eski iPhone Bluetooth aktarım paneli kaldırıldı. Doğrudan Linux Bluetooth eşleşmesi korunur. Tek kategori ve son ayar seçimleri için Beta 23 gerekir. GTK üzerinde sentetik oturumla geçiş denendi. Gerçek cihaz doğrulaması bekleniyor.

**Beta 22** · UFW, Beta 21’in rastgele portuna gelen bağlantıları engelledi. Linux ve iPhone artık TCP 53317 üzerinden bağlanıyor. Ev ağı IPA hizmeti şifreli çerçeveleri yalnızca ilgili yerel oturuma iletir. QR ile bağlantı kurulduğunda bileklik kontrolü, ayar değişiklikleri ve tüm kayıtlı rotaların paylaşımı açık. Son 30 günün eksik kayıtları iki yönde aktarılır. Swift ve Rust arasında ev ağı adresinde sentetik test geçti. Fiziksel telefon doğrulaması açık.

**Beta 20–21** · 16 Aralık 2026. Linux ve Swift arasında oturumluk QR kodu, rastgele bağlantı sınaması ve AES-256-GCM ile çift yönlü eksik kayıt aktarımı eklendi. Sağlık ve antrenman özetleri yedi günlük parçalar halinde eşitlenir. GPS izni ayrı ve aktarım telefondan Linux’a tek yönlüdür. Aynı tür ve başlangıç zamanı tek bileklik varsayımıyla eşleştirilir. İki tarafta farklı mevcut değerler korunur. Silme, düzeltme yayılımı, kalıcı güven ve çoklu bileklik kapsamı açıktır.

- [ ] iPhone'a sağlık ve antrenman özetlerini okuma, saklama ve çevrimdışı görüntüleme ekle. Bugünkü GPS aktarımı tek başına antrenman özeti oluşturmuyor.
- [ ] Her kuruluma ayrı uygulama kimliği ve anahtar ver. Aynı ağda mDNS ile keşif, QR kod veya karşılıklı kod doğrulama ile güven oluştur. Yetkileri ayrı ayrı ver ve geri al.
- [ ] Yerel ağda kimliği doğrulanmış şifreli aktarım kur. Bluetooth'u yakın cihazlarda küçük aktarımlar ve bağlantı kurulumu için kullan.
- [ ] Kaynağın kayıt kimliğini tercih et. Yoksa kaynak cihaz, ölçüm türü, zaman ve ayırt edici alanlardan kararlı kimlik üret. Aynı saniyedeki farklı ölçümleri koru. GPS rotalarını antrenman kimliğiyle bağla.
- [ ] Değişiklik günlüğü, cihaz başına ilerleme, kesintiden devam, silme kayıtları ve çakışma kuralları ekle. Ham SQLite dosyasını eşitleme. Aynı değişiklik iki kez uygulanınca sonuç değişmemeli.
- [ ] Sağlık ve konum kayıtlarının disk üzerindeki korumasını, yedek kapsamını ve anahtar kurtarmayı belirle. Mevcut Linux arşivi ve ayrı rota veritabanı şifresizdir. Geçiş öncesi geri yüklemeyi dene.

**Kabul** — İnternet kapalıyken Linux ve iPhone eşitlenir. Aynı kayıt iki kez gönderildiğinde çoğalmaz. Kesilen aktarım devam eder. Düzeltme ve silmeler çevrimdışı cihaza ulaşır. Telefon kapalıyken PC arşivi açılır.

## Faz 4 — Birden fazla cihazdan canlı kontrol

**Beta 21** · iPhone ön plandayken PC’den nabız, stres, saat, bulma, hava ve eşitleme istekleri ile sekiz ayar desteklenir. İstekler kimlikli, iptal edilebilir ve 90 saniye sürelidir. Kontrol, ayar değişikliği ve rota paylaşımı izinleri ayrıdır. Swift–Rust yerel soket testi sentetik enerji, antrenman ve nabız isteğiyle geçti. Gerçek cihaz doğrulaması ve tam komut kapsamı açık.

- [ ] Cihazlar ekranında bağlantıyı yöneten cihazı, pil düzeyini, erişilebilirliği, son eşitlemeyi ve izinleri göster.
- [ ] İlk uçtan uca işlem olarak Linux'tan nabız isteğini telefona ilet. Telefon ölçümü başlatsın, sonucu ilgili isteğe bağlasın ve bütün yetkili arşivlere aktarsın.
- [ ] Komutlara kimlik, süre sınırı ve iptal desteği ekle. Aynı anda gelen işlemleri sırala. Süresi dolmuş ölçümleri sonradan çalıştırma. Gönderildi, uygulandı ve başarısız durumlarını ayır.
- [ ] Stres, alarm, kadran, hava durumu, bilekliği bulma, bildirim, sağlık ayarları ve antrenman komutlarını desteklenen cihazlarda sırayla ekle. Medya kaynağını seçilebilir yap.
- [ ] Telefon öncelikli, bilgisayar öncelikli ve yalnızca bu cihaz tercihlerini sun. Otomatik geçişi eşleşmenin korunduğu doğrulanınca aç. Bağlantı devrinde aynı anda iki yönetici oluşmasını önle.

**Kabul** — Mali PC'den ölçüm başlatır, bileklik bir kez ölçer ve aynı sonuç iki ekranda görünür. Telefon erişilemezken geçmiş açıktır ve canlı istek açıkça başarısız olur. Erişimi kaldırılan cihaz komut gönderemez. [iOS arka plan sınırları](https://developer.apple.com/library/archive/documentation/NetworkingInternetWeb/Conceptual/CoreBluetooth_concepts/CoreBluetoothBackgroundProcessingForIOSApps/PerformingTasksWhileYourAppIsInTheBackground.html) nedeniyle kilitli ekran ve uygulamanın kapalı olması ayrı test edilir.

## Faz 5 — Android

- [ ] Ortak çekirdekle bağımsız eşleştirme, kurulum, sağlık arşivi, antrenmanlar ve GPS'i tamamla.
- [ ] [Android arka plan bağlantısını](https://developer.android.com/develop/connectivity/bluetooth/ble/background), izinleri, bildirimleri, medya ve desteklenen arama işlemlerini doğrula.
- [ ] Android'i hem bağlantıyı yöneten cihaz hem de yetkili arşiv istemcisi olarak dene. Kurulum, imzalama ve yükseltme adımlarını belgele.

**Kabul** — Android tek başına antrenman kaydeder. Linux, Android ve iOS aynı arşive ulaşır. Bir cihaz çevrimdışıyken diğerlerinde oluşan kayıtlar dönüşte bir kez aktarılır. Telefon değişiminin eşleşmeye etkisi açıkça gösterilir.

## Faz 6 — Windows ve macOS

- [ ] Önce Windows, ardından macOS için doğrudan eşleştirme, çevrimdışı arşiv, grafikler, yedekleme ve cihaz yönetimini taşı.
- [ ] Tepsi veya menü çubuğu, medya, bildirim, güvenli anahtar saklama ve izin akışlarını işletim sistemine uyarla.
- [ ] Her platformda bağımsız kurulum ve sürüm yükseltme paketlerini hazırla. Platforma bağlı kısıtları destek tablosunda yayınla.
- [ ] Beş işletim sisteminde aynı örnek arşivi karşılaştır. Saat dilimi değişimi, uyku gün sınırı, aynı antrenmanın iki kaynaktan gelmesi ve uzun süre çevrimdışı kalan PC'yi dene.

**Kabul** — Windows ve macOS telefonsuz çalışır. Android bilekliğe bağlıyken Linux ve Windows'tan gelen iki komut sıralanır. Beş cihazda ölçüm sayısı, antrenman süreleri ve günlük özetler aynı kurallarla hesaplanır.

## Faz 7 — İsteğe bağlı internet eşitlemesi

- [ ] Varsayılan olarak yerel çalışmayı koru. İnternet eşitlemesini kullanıcı açsın. Kendi sunucusunda Docker ile kurulum ve isteğe bağlı yönetilen hizmet için ortak protokol tanımla.
- [ ] Veri cihazdan çıkmadan uçtan uca şifrelensin. Sunucunun okuyabildiği üst verileri belgele. Çalınan cihazın erişimini kaldırma, anahtar yenileme ve kurtarma akışlarını dene.
- [ ] Farklı ağlarda eksik kayıtları aktar. İnternet üzerinden canlı kontrolü ayrı izinle ve yalnızca iki uç da erişilebilirken çalıştır.
- [ ] Şifreli yedekten temiz cihaza geri yüklemeyi dene. Eşitlemede yayılan yanlış silmelere karşı bağımsız yedek sakla.

**Kabul** — Farklı ağlarda iki cihaz eşitlenir. Sunucu kapatıldığında arşiv, doğrudan bileklik bağlantısı ve yerel eşitleme çalışır. Kullanıcı bulutu kapattığında yerel verilerini korur.

## Faz 8 — Model desteği ve v1.0.0

- [ ] Band 10 için model, yazılım sürümü, platform ve doğrulanan özellikleri bir uyumluluk tablosunda topla. Desteklenmeyen komutları gizle veya açıklamayla devre dışı bırak.
- [ ] Band 9, Band 11 ve Watch Fit ailesi için yetenek keşfi ve model profillerini değerlendir. Her modeli fiziksel cihazda doğrulamadan destekleniyor olarak işaretleme. v1'e dahil olacak ek modelleri Mali ile kesinleştir.
- [ ] Beş platform için temiz kurulum, yükseltme, veri taşıma, şifreli yedekten dönüş, izin reddi, bağlantı kaybı ve çoklu cihaz testlerini sürüm adayında tekrarla.
- [ ] Türkçe ve İngilizce belgeleri, veri saklama açıklamalarını, üçüncü taraf lisanslarını, platform kısıtlarını ve sürüm notlarını tamamla.
- [ ] Mevcut CI ve yayın akışı Linux odaklıdır. Platform derlemelerini, imzalama ve paket doğrulamalarını genişlet. Sürüm adayını yayın etiketi oluşturmadan dene.
- [ ] Tüm fazların test kayıtlarını gözden geçir. Açık hataları çöz veya kapsam değişikliğini açıkça kaydet. **Mali son sürüm adayını kabul etmeden birleştirme yapma.**
- [ ] Onaydan sonra güncel `main` ile farkı incele. Bütünleşmiş sürümü test et, sürüm numaralarını `1.0.0` yap ve `dev` dalını `main` ile birleştir.
- [ ] Yayın onayıyla doğrulanmış `main` commit'ine `v1.0.0` etiketi oluştur. Etiketin uzak depoya gönderilmesi yayın işini tetikler. Paketleri, imzaları, SHA256 özetlerini ve indirme bağlantılarını kontrol et.

**Kabul** — Mali son sürümü onaylar, sürüm paketleri doğrulanır ve tüm platformlarda destek kapsamı açıkça belgelenir.

## Her turda doğrulama

| Alan | Codex'in kontrolü | Mali'nin cihaz testi |
| --- | --- | --- |
| Linux | `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, Türkçe ve İngilizce `cargo test --locked` | Etkilenen özellik ve mevcut işlevler |
| iOS | `ios/tests/run.sh`, ilgili derleme, paket sürümü ve bütünlüğü | İmzalı kurulum, gerçek Band 10, ekran kilidi ve yeniden bağlantı |
| Senkronizasyon | Sentetik kayıtlarla çakışma, çoğaltma, silme, kesinti ve yetki testleri | En az iki cihazla çevrimdışı kalma ve geri dönüş |
| Yeni platform | Derleme, ortak protokol testleri, paket ve yükseltme kontrolü | Temiz kurulum, bağımsız kullanım ve diğer cihazlarla eşitleme |

### Test günlüğü

| Tarih | Sürüm ve kapsam | Sonuç | Sıradaki adım |
| --- | --- | --- | --- |
| 15.12.2026 | Beta 15–16 · iOS | Şehir aramasında klavye kapatma, 0F/04 yenileme, UV, saatlik ayrıntılar, hava kalitesi, Güneş ve Ay alanları. Otomatik GPS ve rota geçmişi. Rahatsız etme ve Bileği çevir seçenekleri kaldırıldı. Otomatik arşivlemeden sonra 390e47d yedeğindeki 97 dosya doğrulandı. Sentetik testler, arm64 IPA derlemesi ve iki LAN adresinden paket karşılaştırması geçti. lld iOS uyarısı sürüyor. | Mali uygun olduğunda cihaz sonucunu değerlendirir. Faz 1 açık. |
| 15.12.2026 | Beta 14 · iOS | Kısayollar bağımsız düğmelere ayrıldı. Kart görseli dosyadan yükleniyor. Ekranlara özel durumlar, otomatik alarm ve kadran okuma, ayar yanıtları ve alarmı yeniden okuyarak kontrol etme güncellendi. On anahtarın her iki yönü, ret, zaman aşımı ve ekranlar arası geçiş için sentetik testler geçti. İmzasız IPA iki LAN adresinden doğrulandı. lld uyarısı sürüyor. | Mali uygun olduğunda cihaz davranışını değerlendirir. Faz 1 açık. |
| 15.12.2026 | Beta 12–13 · iOS | Bağlantıda eşitleme, çekerek yenileme, grafik odaklı geçmiş, cihaz kartı, hava durumu ve diğer kısayollar, ayar anahtarları, uygulama simgesi ve klavye kapatma. Durum kodu eksik dil yanıtı, bilek desteği, sinyal uyarısı ve GPS temizliği için sentetik kontroller geçti. Beta 13 arm64 IPA ve iki LAN adresinde paket eşitliği doğrulandı. lld iOS uyarısı sürüyor. | Mali uygun olduğunda gerçek cihaz sonucunu paylaşır. Faz 1 açık. |
| 15.12.2026 | Beta 10–11 · iOS | Kayıtlı bilekliğe otomatik bağlantı, Bugün simgelerinden ölçüm, eşitleme düğmesi hizası, uyku zaman çizgisi, nabız grafikleri ve Linux ile aynı bölge adları. Duygu kartı, ayarı ve 34/01 sorgusu kaldırıldı. Beta 11 geri yüklenen eşikleri de bileklik bazında saklar. Sentetik testler ve IPA derlemesi geçti. İki yerel adresten paket doğrulandı. lld iOS uyarısı sürüyor. | Mali uygun olduğunda bağlantı ve görünümü değerlendirir. Faz 1 açık. |
| 15.12.2026 | Beta 9 · iOS | Dinlenme nabzı alanı, gece sınırı, TruSleep, stres dosyası aktarımı, kategori hataları ve canlı ölçüm ilerlemesi güncellendi. Apple Music izne bağlı otomatik çalışır. Eski PC aktarımı ve GPS tanılama ekranları kaldırıldı. Sentetik testler, yanıtsız ölçümün tek tekrarı, ret halinde durdurma, arm64 IPA derlemesi ve iki ev ağı adresinden dosya karşılaştırması geçti. lld iOS uyarısı sürüyor. | Mali uygun olduğunda cihaz sonucunu paylaşır. Faz 1 açık. |
| 15.12.2026 | Beta 5–8 · iOS | Kayıt sahipliği, çevrimdışı geçmiş, sağlık, antrenmanlar, cihaz işlemleri, kadranlar, yedekleme ve yerel IPA bağlantısı. Sentetik protokol ve arşiv testleri geçti. Beta 8 imzasız arm64 IPA derlendi. lld iOS uyarısı sürüyor. Bilgisayardan her iki LAN adresiyle dosya eşitliği, kısmi indirme ve diğer yolların reddi doğrulandı. Mali Beta 8’de bağlantıyı ve kısmi veri alımını doğruladı. | Codex kalan işlev farklarını takip eder. Mali’nin kabulü olmadan Faz 1 kapanmaz. |
| 15.12.2026 | Beta 4 · Mali | Bileklik GPS ekranında iPhone kaydı başladı. Duraklatma ve bitişte durmadı. PC’de görünmedi. | Kayıt yaşam döngüsü öncelikli. GPS araştırması ve aktarım beklemede. |
| 15.12.2026 | Band Route Beta 4 · Codex | `ios/tests/run.sh` ile GPS tanılama, şifreli aktivite, tekrar ve bozuk paket testleri geçti. `ios/build-linux.sh` imzasız IPA üretti. lld iOS desteği uyarısı sürüyor. | Cihaz sonucu üst satırda. Faz 1 açık. |
| 15.12.2026 | Band Route Beta 3 · Mali | Mavi bağlantı simgesi göründü. Yürüyüş ve koşuda GPS simgesi ve hazır titreşimi görülmedi. | Faz 1 GPS tanılaması |
| 15.12.2026 | Yerel dev başlangıcı · Codex | Linux biçim ve Clippy geçti. Her dilde 103 test geçti, 18 donanım testi çalıştırılmadı. Swift protokol testleri geçti. | Cihaz doğrulaması ayrı tutulacak |

Yeni satırda tarih, derleme veya commit, platform, sonuç, yeniden üretme adımı ve takip işini belirt. Kişisel verileri çıkar.

### Bekleyen kararlar

- Ek modellerin v1 kapsamı ve cihaz temini.
- Yönetilen senkronizasyon hizmetinin işletilmesi ve maliyeti.
- Her işletim sistemi için asgari sürüm, imzalama ve dağıtım kanalı.
- Gerçek cihaz testlerine göre otomatik bağlantı devrinin destekleneceği modeller.
