# Band 10 · v1.0.0 yol haritası

**Son güncelleme** 15 Aralık 2026 · **Geliştirme dalı** `dev` · **Kararlı dal** `main`

**Hedef** — Linux, Windows, macOS, Android ve iOS üzerinde Huawei hesabı, Huawei Health veya zorunlu bir sunucu olmadan çalışan bir uygulama. Kullanıcı tek cihazla başlayabilmeli, sonradan başka cihazlar ekleyebilmeli ve her birinde kendi sağlık arşivini çevrimdışı inceleyebilmeli.

**Şu anda** — Faz 1 açık. Band 10 ile iPhone bağlantısında mavi simge doğrulandı. Sıradaki iş, açık hava antrenmanında bilekliğin GPS aramasını, hazır titreşimini ve rota kaydını doğrulamak. [İlk test planına git](#gps-testi).

| Sıra | Teslim edilecek sonuç | Durum |
| --- | --- | --- |
| 1 | Band 10 ve iPhone ile günlük kullanım ve bileklikten GPS | Devam ediyor |
| 2 | Beş platformda paylaşılabilecek Rust çekirdeği | Bekliyor |
| 3 | Linux ve iPhone arasında çevrimdışı arşiv ve yerel eşitleme | Bekliyor |
| 4 | Bağlı cihaz üzerinden diğer cihazlardan kontrol | Bekliyor |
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

- [x] Linux'ta hesapsız kurulum, HiChain, sağlık arşivi ve antrenmanlar çalışıyor. Mevcut kararlı sürüm `v0.3.0`.
- [x] iPhone'da doğrudan bağlantı, pil okuma ve müzik kontrolü cihazda denendi.
- [x] Beta 3 ile hesapsız kurulum sonrası mavi telefon simgesi Mali tarafından doğrulandı.
- [ ] Bilekliğin kendi GPS arama simgesini ve ilk konumda hazır titreşimini doğrula.
- [ ] Bileklikten yürüyüş ve koşu başlatma, duraklatma, sürdürme ve bitirme akışını tamamla.
- [ ] Kilitli ekran, uygulamanın arka plana geçmesi, menzil kaybı, yeniden bağlanma ve düşük pil senaryolarını dene.
- [ ] Müzik, bildirim ve gelen aramada desteklenen işlemleri gerçek cihazda tek tek doğrula. İzin reddinde diğer özellikler çalışmalı.
- [ ] Telefon bilekliğe bağlıyken kayıtlı GPS noktalarının Linux'a aktarımını doğrula.

<a id="gps-testi"></a>
### İlk test planı — Bileklikten GPS

Band 10, [açık hava rotası için telefonun konumunu kullanır](https://consumer.huawei.com/lk/support/content/en-us00736738/). Beta 3'te mavi simge görülüyor. Antrenman ekranında GPS simgesi ve titreşim gözlenmedi. Ekrandaki “Yok” ifadesinin anlamı henüz doğrulanmadı.

1. **Codex** — Sonraki betada yalnızca komut kimliği, yön, süre, şifreleme durumu ve sonuç kodu gösteren tanılama ekle. Telefon yetenekleri (`01/10`, alan `16`), ters yetenek bildirimi (`01/3F`) ve GPS parametreleri (`18/01`) için mevcut davranışı kaydet. Bilinmeyen bitleri tahminle değiştirme.
2. **Mali** — PC'nin doğrudan bağlantısını duraklat. iPhone'da Tam Konum izniyle ve mavi simge görünürken açık alanda yürüyüşü seç. Başlatmadan önce ve başlattıktan sonra bileklik ekranını ve uygulamadaki durumu kontrol et. Koşu için tekrarla.
3. **Codex** — GPS isteği (`18/02`) hiç gelmiyorsa yetenek bildirimlerini ve atlanan olayları incele. İstek geliyor ancak konum yoksa izinleri ve ilk konum süresini incele. Konum gönderiliyor ancak kabul edilmiyorsa `18/03` biçimini ve yanıt kodunu denetle. Ham konumu günlüğe yazma.
4. **Mali** — Önce telefondan kayıt başlatılan denemeyi, sonra yalnızca bileklikten başlatılan denemeyi karşılaştır. Ekran kilitliyken kısa yürüyüş yap. Antrenman bitince konum kullanımının durduğunu ve rotanın doğru antrenmana bağlandığını kontrol et.

**Kabul** — Yürüyüş ve koşuda bilekliğin kendi GPS göstergesi, ilk geçerli konumdaki titreşim, kesintisiz rota ve doğru bitiş doğrulanır. Telefonun tek başına rota kaydetmesi yalnızca yedek akıştır. Donanım veya işletim sistemi sınırı çıkarsa kanıtı ve alternatif davranışı Mali ile değerlendir.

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

- [ ] iPhone'a sağlık ve antrenman özetlerini okuma, saklama ve çevrimdışı görüntüleme ekle. Bugünkü GPS aktarımı tek başına antrenman özeti oluşturmuyor.
- [ ] Her kuruluma ayrı uygulama kimliği ve anahtar ver. Aynı ağda mDNS ile keşif, QR kod veya karşılıklı kod doğrulama ile güven oluştur. Yetkileri ayrı ayrı ver ve geri al.
- [ ] Yerel ağda kimliği doğrulanmış şifreli aktarım kur. Bluetooth'u yakın cihazlarda küçük aktarımlar ve bağlantı kurulumu için kullan.
- [ ] Kaynağın kayıt kimliğini tercih et. Yoksa kaynak cihaz, ölçüm türü, zaman ve ayırt edici alanlardan kararlı kimlik üret. Aynı saniyedeki farklı ölçümleri koru. GPS rotalarını antrenman kimliğiyle bağla.
- [ ] Değişiklik günlüğü, cihaz başına ilerleme, kesintiden devam, silme kayıtları ve çakışma kuralları ekle. Ham SQLite dosyasını eşitleme. Aynı değişiklik iki kez uygulanınca sonuç değişmemeli.
- [ ] Sağlık ve konum kayıtlarının disk üzerindeki korumasını, yedek kapsamını ve anahtar kurtarmayı belirle. Mevcut Linux arşivi ve ayrı rota veritabanı şifresizdir. Geçiş öncesi geri yüklemeyi dene.

**Kabul** — İnternet kapalıyken Linux ve iPhone eşitlenir. Aynı kayıt iki kez gönderildiğinde çoğalmaz. Kesilen aktarım devam eder. Düzeltme ve silmeler çevrimdışı cihaza ulaşır. Telefon kapalıyken PC arşivi açılır.

## Faz 4 — Birden fazla cihazdan canlı kontrol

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
| 15.12.2026 | Band Route Beta 3 · Mali | Mavi bağlantı simgesi göründü. Yürüyüş ve koşuda GPS simgesi ve hazır titreşimi görülmedi. | Faz 1 GPS tanılaması |
| 15.12.2026 | Yerel dev başlangıcı · Codex | Linux biçim ve Clippy geçti. Her dilde 103 test geçti, 18 donanım testi çalıştırılmadı. Swift protokol testleri geçti. | Cihaz doğrulaması ayrı tutulacak |

Yeni satırda tarih, derleme veya commit, platform, sonuç, yeniden üretme adımı ve takip işini belirt. Kişisel verileri çıkar.

### Bekleyen kararlar

- Ek modellerin v1 kapsamı ve cihaz temini.
- Yönetilen senkronizasyon hizmetinin işletilmesi ve maliyeti.
- Her işletim sistemi için asgari sürüm, imzalama ve dağıtım kanalı.
- Gerçek cihaz testlerine göre otomatik bağlantı devrinin destekleneceği modeller.
