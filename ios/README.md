# Open Band 10 · iPhone ve Band 10

**Deneysel sürüm.** Önce doğrudan iPhone bağlantısını dene. Dışarıda bilgisayar veya internet gerekmez. Mali, Beta 55’i iPhone ve Band 10 ile doğruladı.

## v0.4.0

Sağlık verilerini JSON veya CSV olarak aktarırken 128 MiB sınırı geçerlidir. Şifre korumasını açmadığında dosya açık metin içerir. GitHub Actions içindeki `iphone-unsigned` çıktısının SHA-256 değerini doğrula ve IPA’yı kurmadan önce imzala.

Health imports and exports support JSON and CSV files up to 128 MiB. Files contain plaintext unless you enable password protection. Verify the SHA-256 checksum of the `iphone-unsigned` Actions artifact and sign the IPA before installing.

**Sağlık** ekranında uyku ve dinlenme özetlerine dokunarak haftalık eğilimleri açabilirsin. Grafiğe dokunarak bir ölçümü seçebilir, üzerinden dikey kaydırarak sayfada gezebilirsin. **Antrenmanlar** listesinden bir kaydı açınca o sırada ölçülen verilerin grafikleri görünür. iPhone konum kaydettiyse rota, hız ve kayıt süresi de aynı kayıtta görünür. Duraklama ve bağlantı kesintilerinde rota çizgisi ve mesafe hesabı kesilir.

Yeni eşleştirmede profil bu iPhone’un Anahtar Zinciri’nde bilekliğe özel saklanır. Önceki sürümlerde saklanmamış bilgileri **Bileklik → Profil ve hedefler** ekranından bir kez girip gönder. Yeniden eşleştirme gerekmez. **Kadranlar** tema adlarını bileklikten okur. **Hava durumu → Yenile** tahmini bağlı bilekliğe otomatik gönderir.

**Health** groups sleep and rest summaries. Tap a summary for weekly trends. Tap a workout to inspect recorded measurements and, when available, its iPhone route, speed and recorded time. Route segments and distance calculations stop at recording gaps.

New pairings save the profile per band in this iPhone’s Keychain. For older pairings, enter and send the profile once under **Band → Profile and goals**. Watch face names come from the band. **Weather → Refresh** sends the forecast to the connected band automatically.

## Beta 50

Hava raporları için bağlantının ilk tahmininde bileklik destekliyorsa önce Celsius seçilir (`0F/05`), ardından hava hizmeti başlatılır (`0F/09`). Aynı bağlantıda sonraki yenilemeler yalnızca tek tahmin turunu gönderir. İlk iki komuttan birinin yanında `—` varsa başarılı yanıt alınamadı. Saatlik ve günlük sıcaklıkların, Ay yüzdesinin ve döngü gününün bileklikte görünmesi cihaz testi bekliyor.

On the first forecast per connection, supported bands receive Celsius selection (`0F/05`) and weather startup (`0F/09`). Later refreshes use a single forecast pass. A dash beside either setup command means no successful reply was received. Hourly and daily temperatures, illumination and lunar day still need verification on the band.

## Beta 49

**Bileklik → Hava durumu → Hava durumu ayrıntıları** açık başlar. Ay doğuşu ve batışının altında evre, aydınlanma yüzdesi ve döngü günü görünür. Bunlar tahmin zamanından hesaplanır. Gelgit bölümünde deniz verisinin indirilememesi ile yakında kullanılabilir tahmin bulunmaması ayrı gösterilir.

Elle, bileklikten ve otomatik yenileme aynı tek turu kullanır. Desteklenen tüm komutlarla sıra `0F/02 → 06 → 01 → 0A → 08 → 0B` olur. **Bileklik tahmin ayrıntıları** yanıt alınan komutların açık veri uzunluğunu gösterir. İlk kullanımda ayrıca oturumluk komut desteği sorgulanır. Bu sürümde bilekliğin kendi Ay kartının yüzdeyi ve günü göstermesi henüz doğrulanmadı. Yerleşik gelgit listesi için dolu paket örneği gerekiyor.

**Band → Weather → Weather details** opens expanded. Phase, illumination and cycle day appear below moonrise and moonset, independently of marine data. Tide download errors are distinguished from unavailable local predictions.

Manual, wrist and scheduled refreshes use one pass. On fully supported devices the sequence is `0F/02 → 06 → 01 → 0A → 08 → 0B`. **Band forecast details** lists plaintext lengths for commands that received replies. Command support is checked separately once per session. Native illumination and cycle day still need hardware verification. The native tide list needs a nonempty protocol sample.

## Beta 48

**Bileklik → Hava durumu → Ay ve gelgit** bölümünde tahmin saatindeki yaklaşık ay ışığı yüzdesi ve döngü günü görünür. Yeni ayın gerçekleştiği yerel takvim günü 1. gün sayılır. Hava ekranı açıkken aynı hava konumuyla Open-Meteo Marine sorgulanır. En fazla 20 km uzaktaki model noktasının saatlik deniz seviyesinden gelecek 24 saat için yüksek ve alçak su saatleri tahmin edilir. Yükseklikler küresel ortalamaya göredir. Hava etkilerini de içerir ve seyir için uygun değildir.

Bilekliğin kendi hava kartında ay yüzdesi ve gününün çıkması cihazda doğrulanmalıdır. **Bileklik tahmin ayrıntıları** son gönderimdeki alanları ve tam ay bilgisi olan gün sayısını gösterir. Dolu gelgit paketinin biçimi bilinmediğinden yerleşik gelgit kartına veri yazılmaz.

**Band → Weather → Moon and tides** shows estimated illumination at the report time and counts the local calendar date of the new moon as day one. While viewing Weather, Open-Meteo Marine receives the same weather location. The app estimates the next 24 hours of highs and lows from hourly sea levels within 20 km. Heights relative to global mean sea level include weather effects. Do not use for navigation.

Check the native moon card separately. **Band forecast details** shows field IDs and the number of complete lunar records. The native tide card still lacks a verified nonempty packet layout.

[Open-Meteo Marine](https://open-meteo.com/en/docs/marine-weather-api) · [USNO phase reference](https://aa.usno.navy.mil/calculated/moon/phases?year=2026)

## Beta 47

- **Bileklik → Hava durumu → Hava raporları** varsayılan olarak açık. Kapatınca hava için otomatik konum ve tahmin sorguları durur. Bileklik destekliyorsa uygulama kapalı raporları, konum sorunlarını ve güncel önbellek bulunmayan ağ hatalarını `0F/0C` ile bildirir. Şehir tercihi korunur.
- **Bileklik → Nabız ve SpO₂ uyarıları** altında yüksek ve düşük nabız ile düşük SpO₂ eşiğini ayrı seçebilirsin. Seçim doğrudan gönderilir. Otomatik ölçüm anahtarları eşikleri değiştirmez. Kayıtlı seçim yoksa yüksek nabız 100, düşük nabız 60 atım/dk ve düşük SpO₂ %92 olarak gösterilir. “Varsayılan” etiketli değerler yalnızca seçim yapınca gönderilir. Kapalı dahil önceki seçimlerin korunur. Değerler bileklikten geri okunmaz.
- **Bileklik → Bildirimler → Telefon bildirimlerini eşitle** genel `02/04` anahtarını değiştirir. iOS Bluetooth bildirim paylaşımı ayrıca gereklidir. Uygulama listesi (`02/0B`) ve hareket hatırlatıcısına eşlik eden `37/01` değişmedi.

- **Band → Weather → Weather reports** defaults to on. Turning it off stops automatic weather location checks and forecasts while preserving the city preference. Supported bands receive disabled, location or network error reports. A fresh cached forecast takes priority over a network error.
- **Band → Heart rate and SpO₂ alerts** sends each selected threshold separately. Automatic measurement switches leave thresholds untouched. Unset alerts show 100 bpm (high), 60 bpm (low) and 92% (low SpO₂). Defaults are only sent when selected. Previous choices, including Off, take precedence.
- **Band → Notifications → Sync phone notifications** controls the general band switch. iOS notification sharing is still required. App filters and activity reminder extensions are unchanged.

### Uyarı eşiklerinin dayanağı / Alert references

Bu değerler Open Band’in yetişkinler için başlangıç seçimleridir. Huawei Health’in fabrika ayarları doğrulanmadı. Dinlenme nabzı çoğu yetişkinde 60–100 atım/dk arasındadır. Band 10’un 60 atım/dk ve %92 eşiklerini desteklediği henüz doğrulanmadı. Uygulama yalnızca gönderim başarılı olduğunda seçimi kaydeder. Bu durum, uyarının tam eşikte tetikleneceğini garanti etmez.

These adult presets are Open Band choices. Huawei Health defaults are unverified. The [AHA](https://www.heart.org/en/healthy-living/exercise-and-physical-activity/fitness-basics/target-heart-rates) gives 60–100 bpm as typical at rest for most adults. [MedlinePlus](https://medlineplus.gov/lab-tests/pulse-oximetry/) advises contacting a provider at 92% or below on a pulse oximeter. Band 10 support for 60 bpm and 92% remains unverified. The app saves the selection after a successful send. It does not guarantee an alert at the exact threshold.

Protocol references (Gadgetbridge, see NOTICE) · [Weather](https://codeberg.org/Freeyourgadget/Gadgetbridge/src/branch/master/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/huawei/packets/Weather.java) · [FitnessData](https://codeberg.org/Freeyourgadget/Gadgetbridge/src/branch/master/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/huawei/packets/FitnessData.java) · [Notifications](https://codeberg.org/Freeyourgadget/Gadgetbridge/src/branch/master/app/src/main/java/nodomain/freeyourgadget/gadgetbridge/devices/huawei/packets/Notifications.java) · [Threshold options](https://codeberg.org/Freeyourgadget/Gadgetbridge/src/branch/master/app/src/main/res/values/arrays.xml)

## Beta 46

**Bugün → Ayarlar → Antrenman kaydı → Her Zaman izni iste** ile arka planda GPS başlatma izni isteyebilirsin. İlk kullanımda önce Kullanırken izni ver. iOS ikinci istemi göstermezse **iOS Ayarlarını aç → Konum** üzerinden Her Zaman ve Tam Konum’u seç. Antrenman kaydı alanında **Her Zaman · Tam** göründüğünü doğrula. İzin vermek rota kaydını başlatmaz. Bileklik GPS’i kapattığında veya bağlantı kesildiğinde kayıt durur.

Gerçek cihaz testi için Open Band 10’u zorla kapatmadan başka bir uygulamaya geç, ekranı kilitle ve bileklikten açık hava yürüyüşü hazırlığını aç. Telefonu açmadan önce GPS simgesini kontrol et. GPS bağlantı ayrıntılarında `GPS BG START` konum isteğini, `BG FIRST UPDATE` iOS’tan ilk konum bildirimini, `BG FIRST FIX` ilk kullanılabilir konumu gösterir. `FG` ön planı belirtir. Çıkışta `STOP` satırını kontrol et. Tanılama koordinat içermez.

Use **Today → Settings → Workout recording → Request Always access** to allow a background GPS start. Grant While Using the App first. If no upgrade prompt appears, use **Open iOS Settings → Location** and select Always and Precise Location. Verify **Always · Precise** under Workout recording. Granting permission does not start route recording. Recording ends when the band stops GPS or disconnects.

Switch to another app without force-quitting Open Band 10, lock the phone, then open Outdoor walk on the band. Check the GPS icon before unlocking. GPS connection details show the location request (`GPS BG START`), first callback (`BG FIRST UPDATE`), first usable position (`BG FIRST FIX`) and end of recording (`STOP`). `FG` indicates foreground events. Diagnostics omit coordinates.

## Beta 45

Telefon bilgisi ve ters yetenekler güncellendi. Kayıtlı hesapsız bağlantıda bileklik destekliyorsa `01/35` onayından sonra GPS ön kurulumu başlar. `18/07` içindeki iki 8 baytlık alanın anlamı bilinmediğinden bu denemede ikisi de sıfırdır. Yeniden bağlantı konum okumaz. Açık hava yürüyüşünde `DF` maskesiyle tek nokta, hız, yön veya yükseklik alınamazsa bu değerler sıfır olacak şekilde 123 baytlık çerçeveye sığar. Çıkışta uygulama `18/02` yanıtı göndermez. Hava tahmininin ardından desteklenen cihazlara boş gelgit listesi gönderilir.

Gerçek cihazda GPS ayrıntılarından telefon bilgisi istek sayısını, `18/04`, `18/06`, iki `18/07` ve hareketsizken `18/03` boyunu kontrol et. GPS simgesini ayrıca bileklikten doğrula. Son paket yoldayken çıkılırsa `0001E465` normal bitiş sayılır.

Phone information and reverse capabilities were updated. On an account-free reconnect, supported bands start GPS setup after acknowledging `01/35`. Both unidentified eight-byte fields in `18/07` are zero-filled for this test. Reconnecting does not read location. With mask `DF`, a single point fits a 123-byte frame even when speed, bearing or altitude is unavailable and encoded as zero. The app sends no `18/02` reply on exit. Forecasts include an empty tide list on supported devices.

On hardware, check the phone information request count, `18/04`, `18/06`, two `18/07` uploads and stationary `18/03` size in GPS details. Verify the GPS icon separately on the band. A late `0001E465` for an outstanding upload after exit is treated as a normal end.

## Beta 44

GPS ayrıntıları, liste dolduğunda önce eski konum paketlerini eler. Köşeli parantezlerde alan numaraları görünür. Telefon bilgisi istek ve yanıtlarını değerleri paylaşmadan karşılaştırabilirsin. Bilekliğe gönderilen komutlar değişmedi.

GPS details discard older position packets first when the list fills. Brackets show field IDs so you can compare phone information requests and replies without sharing values. Outgoing commands are unchanged.

## Beta 43

Uygulama artık gönderdiği GPS paketine yanıt beklerken bileklikten gelen şifresiz `18/03` başarı yanıtını sayar. GPS bağlantı ayrıntılarında gönderilen ilk çerçevenin boyu da görünür. Paket onayı, bileklikte GPS simgesinin görüneceğini garanti etmez.

While waiting for a GPS upload reply, the app now counts the band's unencrypted `18/03` success response. GPS connection details include the first frame size of each upload. Acknowledgment alone does not confirm that the watch displays a GPS icon.

## Beta 42

Antrenmanlar → GPS → GPS bağlantı ayrıntıları bölümünde son oturumdaki komutları ve durum kodlarını inceleyebilirsin. Koordinatlar bu listeye girmez. Açık hava yürüyüşü hazırlık ekranında bileklikten gelen onayları ayrıca kontrol et.

Workouts → GPS → GPS connection details shows session commands and status codes without coordinates. Check for prompts on the band when opening Outdoor walk.

## Beta 41

Bileklikten başlatılan hava yenilemesinde güncel hava önce, desteklenen saatlik ve günlük tahmin ardından bir kez gönderilir. Bu yol sıcaklık birimini değiştirmez. Elle şehir gönderimindeki tekrarlar korunur. Huawei Health kaydındaki son 0F/0B alanları bilinmediği için eklenmedi. Open Band 10 ile cihaz testi bekleniyor.

A wrist refresh now sends current conditions first, followed by one supported forecast transfer, without writing the temperature unit. Manual city transfers retain their retries. The final 0F/0B payload seen in Huawei Health is unknown and omitted. Device validation with Open Band 10 is pending.

## Beta 40

Yeni eşleşmelerde Bluetooth onayı beklenir ve ardından kayıtlı anahtarla kurulum oturumu açılır. Önce mevcut bağlantını dene. Bilekliği sıfırlama. Eşleştirme durursa Bağlantı ekranındaki işlem sırasını ve hata mesajını paylaşabilirsin. Bu sıra yalnızca bellekte tutulur ve kişisel bilgi içermez.

New pairings wait for Bluetooth confirmation before starting setup with the saved key. Try your existing connection first. Do not reset the band. If pairing stalls, share the command sequence and error from Connection. The sequence stays in memory and contains no personal information.

## Beta 36

Manuel nabız ve stres ölçümleri kaydedilince etkin Wi-Fi oturumunda tek kayıt olarak öncelikle PC’ye gönderilir. Open Band 10’u ön planda tut.

Keep Open Band 10 in the foreground. Manual heart rate and stress readings use a priority single-record transfer over the active Wi-Fi session.

## Beta 35

Yeni eşleştirmede ve sıfırlama sonrasında kişisel bilgilerini gir. Uygulama kurulum tamamlanınca profili bilekliğe gönderir. Yeniden bağlanırken form açılmaz. Otomatik nabız ayarını ayrıca kontrol et.

New and reset pairings require a personal profile. The app sends it after setup. Reconnecting skips the form. Check automatic heart rate separately.

The paired PC can provide a calorie estimate for a workout and selected activity minutes. Estimates are marked in the app. Sync and backup keep the original samples.

Eşleşmiş bilgisayardan gelen antrenman ve aktivite kalorisi tahminleri uygulamada etiketlenir. Eşitleme ve yedekler özgün ölçümleri korur.

## Beta 34

After pairing, check your profile on Today. Only a confirmed profile send hides the reminder. Supported bands receive weight in both whole and hundredths of a kilogram. Existing calorie records stay unchanged.

Eşleştirmeden sonra Bugün ekranından profilini kontrol et. Hatırlatma, bileklik profil gönderimini onayladığında kalkar. Destekleyen cihazlara kilo hem kilogram hem de kilogramın yüzde biri cinsinden gönderilir. Eski kalori kayıtları değişmez.

## Beta 33

**Geçiş** · Yeni kimlik `com.mali.openhuaweiband10`. iOS ayrı bir uygulama kurabilir. Eski uygulamayı silme. Önce şifreli sağlık yedeği al. GPS kayıtları ve eşleşme anahtarları bu yedeğe dahil değildir. **Bugün** bölümündeki dişli uygulama dilini, temayı ve adım hedefini değiştirir. **Sağlık** bölümünde tarih ve kaynak seçilir. **Antrenmanlar** bölümünde bileklik geçmişi ile iPhone rotaları bulunur. **Bileklik** bağlantıyı, ayarları, alarmları, kadranları ve hava durumunu yönetir. **Arşiv** içe aktarma ve yedekleme içindir.

Uygulama açıldığında veya ön plana geldiğinde son bağlantının kimliği ve Anahtarlık kaydı varsa otomatik bağlanmayı dener. **Bağlantıyı kes** aynı oturumda otomatik bağlantıyı durdurur. **Bileklik** altında bağlantı kesikken otomatik bağlantı tercihini değiştirebilirsin. İlk eşleşme elle yapılır.

**Bugün** ekranında kalp veya stres simgesine dokunarak ölçümü başlat. Kartın geri kalanı geçmişi açar. Grafikte parmağını kaydırarak saati ve ölçümü incele. Uyku evrelerinde yalnızca bitişik kayıtlar çizgiyle bağlanır. Duygu sorgusu eşitlemeden çıkarıldı. Antrenman bölgeleri bu telefondan ilgili bilekliğe başarıyla gönderilmiş son ayarlara dayanır. Ayar yoksa varsayılan eşikler belirtilir. Bileklikten güncel eşikler okunmaz.

**Bugün** son yedi gün içinden geçmiş bir günün ölçümünü gösterdiğinde tarihini de belirtir. Dinlenme nabzı ayrı kayıttan alınır. Uyku grafiği bilinmeyen evreleri atlar ve gece yarısını aşan kesintisiz uykuyu birleştirir. Canlı ölçümde geçerli atım sayısı görünür. İlk veri gelmezse uygulama bir kez daha dener. Son kayıt gösterilirse zamanına dikkat et. Apple Music bağlantı kurulunca medya izniyle otomatik izlenir. PC aktarımı Bileklik → Linux PC bölümündedir.

Bağlantı onaylandığında tam eşitleme otomatik başlar. Bugün, Sağlık, Antrenmanlar ve Bileklik ekranlarında aşağı çekerek tüm verileri eşitleyebilirsin. Grafikte ölçüme dokunarak saatini gör.

Alarmlar ve Kadranlar açılınca kayıtlar otomatik okunur. Her işlem yalnız kendi ekranında durum bildirir. Çizgi simgesi daha önce ayarlanmamış bir anahtarı doğrudan kapatmaya da izin verir. Bileklik açıkça reddettiğinde önceki seçim korunur. Gönderildi mesajı cihazdaki değerin geri okunduğu anlamına gelmez.

Bileklik sekmesinde cihaz kartına dokunarak bağlantı ayarlarına ulaş. Anahtarlar bu telefonun son gönderdiği ayarı gösterir. Bilinmeyen ayarlar ayrıca işaretlenir. Destek bildirildiğinde bilek seçimi görünür. Dil ve birimler için durum kodu yoksa gönderildi bilgisi verilir.

Tam eşitleme her kategoriyi ayrı işler. Başarılı kayıtlar korunur. Telefon arşivi uygulama alanında iOS dosya koruması ile tutulur. Arşiv yalnızca uygulamanın JSON ve CSV dosyalarını içe ve dışa aktarır. Var olan ölçümler korunur. Şifreleme varsayılan olarak kapalıdır. Şifreyle korumak için şifreni iki kez gir ve güvenli bir yerde sakla. Şifreli dosyayı açarken uygulama şifreni ister. Eski .backup dosyalarını önce önceki sürümde geri yükleyip JSON olarak dışa aktar. Otomatik yedekleme durdu. GPS ve eşleşme anahtarları dışa aktarılmaz.

**Bileklik yedeği** yalnızca aynı bileklik için bu iPhone’da tutulur. Alarm listesi, etkin kadran ve bu uygulamadan onay alınmış bazı ayarları kapsar. Mevcut alarmlar silinmez. Kadran yüklemesinde yalnızca güvenilir 194 × 368 .hwt paketlerini kullan. Yerel stres hesabı tahmindir. Şehir araması Open-Meteo’yu kullanır.

Bağlantı onaylanınca ve bağlantı sürdükçe 15 dakikada bir tam eşitleme ve hava durumu yenilemesi başlar. iOS uygulamayı askıya aldığında veya bileklik meşgulken geciken işler ilk fırsatta bir kez çalışır.

Ekran kilitliyken uygulama iOS’tan arka plan yenilemesi ister. Bluetooth olaylarında da zamanı gelen yenileme kontrol edilir. iOS zamanlamayı belirler ve arka plan süresini sınırlayabilir. Arka planda önce hava durumu gönderilir.

**Hava durumu** varsayılan olarak Otomatik seçeneğini kullanır. Koordinatlar iki ondalığa yuvarlanır. Yer adı Apple konum hizmetinden, tahmin Open-Meteo’dan alınır. Konum izni varsa arka planda yeni konum bulunamadığında en fazla 12 saat önce alınmış konum kullanılabilir. Tahmin yenilense de konumun yaşı değişmez. Her yenilemede tahmin bir kez gönderilir. Hava durumu rota kaydetmez. Konum izni olmadan Sabit şehir seçilebilir. Önceki şehir seçimi saklanır. Bilekliğin yenileme isteği de etkin konumu kullanır. Arama klavyesi Ara, Bitti veya kaydırma ile kapanır. Güncel hava, saatlik ve günlük tahminler, UV, Güneş ve Ay verileri cihazın destek bildirimine göre gönderilir. Ay doğuş ve batış saatleri yaklaşık hesaplanır. Ağ hatasında iki saatten eski tahmin gönderilmez.

**GPS** bağlantısı onaylanmış bileklik şifreli konum isteği gönderince otomatik başlar. Bu istek antrenman başlamadan Antrenman kaydı alanında gelebilir. Konumlar bilekliğe gönderilir ve telefonda saklanır. GPS kapatma mesajı veya bağlantı kaybı kaydı durdurur. Kapatma mesajı mola ve bitişi ayırmaz. Sonraki açılış ayrı bir rota oluşturur. İlk dakika bellekte tutulur ve bir dakikadan kısa kayıtlar atılır.

## Linux PC · Wi-Fi

Bilekliği iPhone’a bağlı bırak. İki cihaz aynı yerel ağdayken Linux’ta **Bileklik → iPhone · Wi-Fi → Wi-Fi oturumu başlat** seçeneğini aç. Linux kendi boşta olan Bluetooth bağlantısını bırakır ve oturum boyunca doğrudan bağlantı denemelerini duraklatır. Yeniden eşleştirme gerekmez.

1. iPhone’da **Bileklik → Linux PC** bölümüne gir. Kendi bilgisayarındaki yeni QR kodunu üç dakika içinde okut veya oturum kodunu gir. Bilgisayarda QR için `qrencode`, ağ adresi için `ip` kullanılır.
2. Eşitleme son 30 günün eksik bileklik kayıtlarını iki yönde ekler. Adım, mesafe, enerji, nabız, dinlenme nabzı, SpO₂, stres, uyku ve antrenman özetleri aktarılır. Açık oturumda son gün 15 dakikada bir eşitlenir. Aynı tür ve başlangıç zamanında yerel değer korunur. Silmeler ve düzeltmeler karşı cihaza yayılmaz. Tek bileklik kullanımı hedeflenir.
3. QR bölümü yalnızca bağlantıyı yönetir. Linux’ta **Bugün** sekmesindeki nabız veya stres kartına tıkla. Aynı karta tekrar tıklayarak iptal edebilirsin. **Eşitle** tüm sağlık verilerini günceller. Linux tek kategori istese de iPhone tüm verileri eşitler. **Bileklik** sekmesinde saat, hava durumu, bulma ve sekiz ayar bulunur. Ayarlar iPhone’daki son seçimleri gösterir. Tüm kayıtlı GPS rotaları PC’ye otomatik aktarılır. Rotalar PC’de antrenmanlarla zamanlarına göre eşleşir. İki Linux veritabanı da diskte şifresizdir.
4. Open Band 10 ön planda kalsın. Tek seferde bir istek işlenir. 90 saniyeyi aşan istekler düşer. İptal, önceden uygulanmış değişiklikleri geri almaz. Eşleşme iki cihazın anahtarlığında saklanır. Aynı ağda uygulamayı tekrar açınca eşitleme başlar. iOS izin verdiğinde arka planda son günün sağlık kayıtları da eşitlenir. Zamanlama değişebilir. Erişimi kaldırmak için Linux’ta **iPhone’u unut**, iPhone’da **PC’yi unut** seçeneğini kullan. PC adresi değişirse eşleşmeyi iki tarafta da silip yeni kodu okut.

iPhone çevrimdışı olduğunda Linux otomatik olarak doğrudan Bluetooth kullanımına döner. **Bileklik → Bluetooth** üzerinden doğrudan eşleştirme ve eşitleme kullanılabilir. Wi-Fi oturumu Linux eşleşmesini veya anahtarlarını silmez.

Her iki uygulamayı da güncelle. Eski QR kodları geçersizdir. TCP 53317 kullanılır. Ev ağındaki IPA hizmeti varsa şifreli verileri yerel oturuma iletir. Oturum kodunu gizli tut. Yerel aktarım AES-256-GCM kullanır. HiChain anahtarları, Apple Sağlık içe aktarımları ve yedek anahtarları aktarılmaz. Fiziksel cihaz doğrulaması bekleniyor.

## Ev ağından yükleme

`ios/share.sh` bu bilgisayarda NetworkManager ile etkin ev profilini seçer ve kullanıcı oturumunda `band-route-ipa.service` hizmetini etkinleştirir. Yalnızca `192.168.1.0/24` ağındaki cihazlara `http://<bilgisayar>.local:53317/BandRoute.ipa` yolundan en güncel tamamlanmış sürüm sunulur. Sürüm numaralı dosya yoksa eski Beta paketleri kullanılabilir. HTTP bağlantısını aynı ağdaki diğer cihazlar da kullanabilir. LocalSend aynı portu isterse `systemctl --user stop band-route-ipa` ile paylaşımı durdurup daha sonra `systemctl --user start band-route-ipa` ile açabilirsin. Sunucu imzalama yapmaz. Yerel HTTP desteği yükleyici uygulamaya bağlıdır.

## Kurulum

iOS 16 veya üstü gerekir. Mac’te `BandRoute.xcodeproj` dosyasını Xcode ile açıp **Signing & Capabilities** altında kendi takımını ve benzersiz uygulama kimliğini seç. iPhone’da çalıştır. Linux’ta oluşturulan `BandRoute-v0.4.0-unsigned.ipa` dosyası da cihaz için imzalanmalıdır. Linux bağlayıcısı iOS desteği konusunda uyarı verir. [Yayımlanan sürümde](https://github.com/maliv2/open-huawei-band-10/releases/latest) Xcode ile derlenen imzasız IPA bulunur.

## Dışarıda kullanım

1. **Bağlantıyı hazırla.** [Huawei tek telefon bağlantısı belirtiyor](https://consumer.huawei.com/en/support/content/en-us15933477/). Önce eski bağlantıdaki verileri eşitle. Linux uygulamasından Ctrl+Q ile çık ve PC’nin otomatik olarak yeniden bağlanmasını önle. Bilekliği sıfırlama. Yeni HiChain eşleşmesi eski cihazın yeniden eşleştirilmesini gerektirebilir. Linux anahtarı telefona kopyalanmaz.
2. **Doğrudan bağlantı** bölümünde arama bildirimlerini isteğe göre ayarla. **Band 10’u ara** düğmesine bas, kendi cihazını seç. İlk eşleştirme uyarısını oku. Geçiş istiyorsan telefondan ve bileğinden onayla. Pil seviyesinin görünmesi kurulumun tamamlandığını göstermez. Simge griyse veya bileklik eşleştirme hatası verirse **Hesapsız kurulumu tamamla** seçeneğini aç. Ekranda açıklanan üç Huawei beyanını kabul ediyorsan onayla. Uygulama mevcut anahtarı kullanır, saati eşitler ve hesapsız kullanım bildirir. Hesap değiştirme komutu gönderilmez. **Bileklik bağlantı durumunu onayladı** yalnızca son komutun yanıtıdır. Mavi simgeyi bileklikte kontrol et. Uygulama onaydan sonra kayıtlı anahtarla yeni bir HiChain oturumu açar. Kısa süreli bağlantı kesilmesi beklenir. İsteğe bağlı cihaz bilgisi sorgusu (01/07) yanıtsız kalırsa sekiz saniye sonra saat eşitlemesine geçer. Hata halinde ekrandaki komut ve varsa hata kodunu not al. Anahtar iPhone’un yerel anahtarlığında saklanır. Uygulamayı yeniden açtığında aynı cihazı seçebilirsin.
3. Bileklikten açık hava antrenmanını aç. İlk kullanımda iPhone’da Tam Konum izni gerekir. iOS arka planda konuma erişimi sınırlayabilir.
4. **Antrenmanlar** listesinden ilgili kaydı aç. Tüm rotaları silmek için **Bugün → Ayarlar → Antrenman kaydı** bölümünü kullan.
5. **Apple Music** için medya erişimi ver, telefonda oynatmayı başlat ve bileklikteki müzik ekranını aç. Oynat, duraklat, önceki ve sonraki parça komutları desteklenir. Ses açma ve kısma komutları iPhone’un medya çıkışına 15 kademeli olarak iletilir. iOS sürümüne ve ses çıkışına göre sonuç değişebilir. Değişiklik doğrulanamazsa Bileklik ekranında uyarı görünür.
6. **iOS arama bildirimleri** için Bluetooth ayarlarında bilekliğin sistem bildirimlerini paylaşmasına izin ver. Bu izin diğer bildirimleri de kapsayabilir. iOS bildirim paylaşımı açıldığında bilekliğin Apple Bildirim Merkezi servisine (ANCS) abone olması gerekir. Aramanın gösterilmesi ve bilekten reddetme cihaz yazılımına bağlıdır. Uygulama hücresel aramaları kendisi yanıtlamaz veya sonlandırmaz. Bağlantı düğmesi iOS’taki kalıcı paylaşım iznini değiştirmez.

## Direct iPhone setup

This experimental build targets iOS 16+. Open the Xcode project, select a signing team and unique bundle ID and run on your device. Alternatively, with Swift and the Darwin Swift SDK installed, run `ios/build-linux.sh` and sign `target/BandRoute-v0.4.0-unsigned.ipa` for your device. The cross-linker warns about iOS support. The [public release](https://github.com/maliv2/open-huawei-band-10/releases/latest) provides an unsigned IPA built with Xcode.

1. Sync previous data and disconnect the previous host. A new pairing may replace the Linux pairing. No Linux secret is transferred. Do not factory reset the band.
2. In **Direct connection**, choose notification permissions, tap **Find Band 10**, select your device and confirm on the band. If the band reports pairing failure or a grey icon, choose **Complete account-free setup** and proceed only if you accept the listed Huawei statements. This synchronizes time and declares offline use without switching accounts. Verify the phone icon on the band separately from the connection status reply.
3. Open an outdoor workout on the connected band. Grant precise location on the iPhone when prompted. Tap the matching workout under **Workouts** to see its route. Delete all routes under **Today → Settings → Workout recording**.
4. Test play, pause, track changes and volume with Apple Music. Volume uses the system media slider in 15 steps. Support depends on iOS and the output route. Check the Band tab for unconfirmed changes. For calls, allow system notification sharing only if you trust the band. It may receive other notifications. Direct call presentation and actions require ANCS support from the firmware. The app does not answer cellular calls itself.

## Linux PC over Wi-Fi

Keep the band connected to the iPhone. On the same local network, open **Band → iPhone · Wi-Fi → Start Wi-Fi session** on Linux. Linux releases its own idle Bluetooth connection and pauses direct connection attempts during the session. No new pairing is necessary.

1. Open **Band → Linux PC** on iPhone. Scan your own PC’s QR code within three minutes or enter the session code. Linux uses `qrencode` for the QR image and `ip` to find the local address.
2. Sync fills gaps from the past 30 days on both devices for steps, distance, energy, heart rate, resting heart rate, oxygen, stress, sleep and workout summaries. The last day refreshes every 15 minutes during the session. The local value wins for the same metric and start time. Edits and deletions do not propagate. This version assumes one band.
3. The QR panel manages the connection. On Linux, click the heart rate or stress tile in **Today** to measure. Click again to cancel. **Sync** updates all health categories. The iPhone also runs a full sync when Linux requests a single category. **Band** includes clock, weather, find and eight settings. Settings show the last choices saved on iPhone. All saved GPS routes are copied to Linux automatically. Routes match workouts by time. Both Linux databases are unencrypted on disk.
4. Keep Open Band 10 in the foreground. One command runs at a time. Requests expire after 90 seconds. Cancellation cannot undo applied changes. Linux and iPhone save the pairing in their keyrings. Reopening the app on the same network starts a sync. iOS background refresh can exchange the last day of health data when scheduled. Timing varies. To revoke access, use **Forget iPhone** on Linux and **Forget PC** on iPhone. If the PC address changes, forget both entries and scan again.

When the iPhone goes offline, Linux returns to direct Bluetooth automatically. Direct pairing and sync are available under **Band → Bluetooth**. Wi-Fi sessions preserve Linux pairing and keys.

Update both apps and generate a new QR code. The app uses TCP port 53317. If present, the home IPA service relays encrypted frames to the local session. Keep the session code private. Local transfers use AES-256-GCM. HiChain keys, Apple Health imports and backup keys stay on their original device. Hardware validation is pending.

## Beta 33 on iPhone

The new bundle ID is `com.mali.openhuaweiband10`. Keep the old app and export an encrypted health backup before switching. Pairing secrets and GPS history are outside this backup.

Alarms and Watch faces fetch their lists on opening. Feedback stays with the corresponding action. The minus menu lets you turn off an unknown setting directly. Explicit refusals retain the last selection. A sent message does not imply that the current state has been read back.

A confirmed connection triggers full sync. Pull down on Today, Health, Workouts or Band to refresh all categories. Tap the device card for connection controls. Switches show the last setting sent from this phone, with unknown values marked. Wrist selection requires reported support.

Opening or foregrounding the app tries the last authenticated band with a saved Keychain entry. Disconnect pauses automatic connection for this session. The reconnect preference is available while disconnected. Initial pairing is manual.

Tap the heart or stress icon in Today to measure. Tap the rest of the card for history. Tap a reading on the chart to inspect readings. Only adjacent sleep stages are connected. Sync skips emotions. Workout zones use the last settings successfully sent from this phone to the selected band, with a labeled fallback to defaults. The app cannot read current zone thresholds back from the band.

Today dates earlier readings from the last seven days. Resting pulse uses a separate measurement. Sleep excludes unknown stages and joins continuous sleep across midnight. Live measurement shows valid beats and retries once if no data arrives. A dated fallback is a saved reading. Apple Music detection starts automatically with media permission after connection. PC transfer is available under Band → Linux PC.

Today includes connection, daily metrics and settings. Health shows daily metrics and trends. Workouts includes band summaries and matching local routes. Band includes watch faces, manual notifications, alarms, display, profile, weather and a local settings snapshot. Archive imports and exports the app’s JSON and CSV files. Existing readings take priority. Password protection defaults to off. Enter and confirm a password to encrypt the file and keep it safe for import. Before upgrading, restore any legacy .backup files in the old version and export JSON. Automatic backups have stopped. Exports exclude pairing keys and routes.

Full sync and weather refresh run on confirmation and every 15 minutes while connected. Missed cycles coalesce into one when iOS resumes the app and the band is available.

iOS schedules background app refresh at its discretion. Bluetooth events also check for due work. Weather takes priority in the background.

Weather defaults to Automatic. Coordinates rounded to two decimal places are used for Apple place names and Open-Meteo forecasts without recording a route. With permission, a background refresh can reuse a location less than 12 hours old. Downloading a forecast does not reset the location timestamp. Each refresh sends one forecast. Fixed city retains your previous city and works without location permission. Band refresh requests use the active mode. UV, hourly details, solar events, estimated moonrise and moonset and lunar phase depend on reported capabilities. A cached fallback must be within two hours. Search, Done or scrolling dismisses the keyboard.

GPS recording starts automatically on an encrypted request from the confirmed band, possibly while still on its GPS screen. The iPhone sends locations to the band and keeps routes locally. GPS off or disconnect stops capture. Pause and finish use the same signal. A new request starts a separate route. The first minute is buffered and shorter recordings are discarded. Background starts are subject to iOS location permissions and execution limits.

The optional home download service uses `ios/share.sh` on the configured Linux host. It serves the latest completed versioned IPA, falling back to legacy Beta packages, at `/BandRoute.ipa` on port 53317 over local HTTP. LocalSend uses the same port. Signing is separate.

## Protocol checks

Run `ios/tests/run.sh` on macOS or Linux. Linux uses Apple's Swift Crypto package for synthetic HiChain exchanges. The tests exercise framing, GPS fields, pairing, reconnect, tampered proofs, weather/lunar/coastal tide TLVs and encrypted payloads. They do not exercise CoreBluetooth, iOS Keychain, background execution or watch firmware.

### Beta 53 · Hardware-verified weather, lunar details and coastal tides

The complete Huawei Band 10 weather, lunar and coastal tide protocol is documented in [docs/weather-protocol.md](../docs/weather-protocol.md) and verified on real Huawei Band 10 hardware with **Open Band 10 Beta 53** (`target/BandRoute-Beta53-unsigned.ipa`):

- Both **lunar details** (moonrise, paired moonset, phase, illumination percentage and lunar cycle day via `0F/08` + `01/05` + `18/07`) and **coastal tides** (`0F/0B` with `0x84` before `0x03`, UTF-8 station name `<= 60` bytes, 8-day window starting yesterday) work on Band 10.
- Full Huawei CN (`0F/06` bit 2) and Global weather condition code tables, `0F/09 -> 0F/05 -> 0F/02 -> 0F/06 -> 0F/0A -> 0F/01 -> 18/07 -> 0F/08 -> 0F/0B` sequence, and band-initiated `0F/04` (`01=01`/`01=02`) refreshes with encrypted `Wire.ok` acknowledgments are covered by automated regression tests in `ios/tests/main.swift`.

The direct connection uses Huawei FE86, FE01 and FE02, HiChain ISO and GPS service 0x18. Locations use the reported capability mask and single or grouped packets (up to 16 points). Linux uses the encrypted local Wi-Fi session described above. Apple references include [system music player](https://developer.apple.com/documentation/mediaplayer/mpmusicplayercontroller/systemmusicplayer), [ANCS connection option](https://developer.apple.com/documentation/corebluetooth/cbconnectperipheraloptionrequiresancs), [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) and [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterServiceSpecification/Specification/Specification.html).
