# Band 10 · iPhone özellik haritası

Beta 40 bağlantısı Mali tarafından doğrulandı. Çalışan eşleşmeyi koru. Bu test **yalnızca SE zaten Huawei Health ile bağlıysa** yapılabilir. Diğer iPhone'a bağlıysa burada dur. Sıfırlama, Cihazı unut, eşleşmeyi kaldır, yeniden eşleştir veya anahtar taşıma yok. SE'ye geçiş ayrı bir karar.

## Hazırlık

1. SE'de Huawei Health → Cihazlar → Band 10 kartında **Bağlı** yazdığını kontrol et. Bağlıysa test boyunca diğer istemcilerden eşitleme başlatma. Telefonu USB'de tut. Uygulamayı ön planda bırak. Menü adları bölge, uygulama ve firmware sürümüne göre değişebilir.
2. Kendi notuna uygulama, iOS ve bileklik yazılım sürümlerini, dil ve birimi yaz. İlk anahtar konumlarını not et. İsim, seri numarası, adres, konum, ölçüm veya ekran görüntüsü kaydetme. İzinleri topluca değiştirme. Olmayan seçeneği atla.
3. Önce **B**, sonra **W**, sonra **M**. İlk turda diğer testleri beklet. Her blok başında 30 sn dokunmadan bekle. Önceki eşitleme bitmediyse daha uzun bekle. Bir hamleyi işaretle, uygula, sonuç gelince en az 10 sn bekle, sonucu gir. Hava ve eşitlemede 60–90 sn, arka planda 2 dakika bekle.
4. Tabloda her **›** ayrı kayıt adımıdır. **Tersine çevir › geri al** başlangıç açıksa kapat → aç, kapalıysa aç → kapat demek. Kaydet gerekiyorsa aynı adımda kaydet. Bir ayarı değiştirirken başkası da değişirse sonucu belirsiz işaretle ve ilk duruma dön. Kritik bildirim, alarm, takip ve sağlık uyarılarını devre dışı bırakma. Geri dönüşü belirsizse atla.
5. Bir özellik için aynı hareketi ikinci turda tekrarla. Bileklik ve telefon sonucu farklıysa kısmi işaretle. Komut görülmezse önce B kontrolünü tekrarla. Kayıt durunca son ayarları kontrol et.

## Sıra ve uygulama

Her satırdaki kodu tek başına veya bölüm harfini kullanabilirsin. Komutlar mevcut Swift kodundan adaylardır. Henüz deneyle doğrulanmadı.

| Kod | İşlem sırası | Aday |
|---|---|---|
| B01 | Cihaz kartında bekle ve hiçbir şeye dokunma | Boşta |
| B02 | Sağlık ana ekranını aşağı çekip bir kez eşitle | TX + RX |
| B03 | Cihaz kartına dön ve pil göstergesini kontrol et | 01/08 veya önbellek |
| W01 | Hava durumu raporları sayfasını aç | 0F |
| W02 | Hava raporlarını kapat, zaten kapalıysa atla › Hava raporlarını aç | 0F/05,09 |
| W03 | Bileklikte hava kartını aç › Telefonda bir kez eşitle › Bileklikte saatlik tahmini aç › Günlük tahminlere kaydır › UV, nem, rüzgâr ve hava kalitesi alanlarını kontrol et › Gün doğumu, gün batımı ve ay evresi alanlarını kontrol et | 0F/04,0C,01,08 |
| W04 | Sıcaklık birimini diğerine geçir › Bileklikte birimi kontrol et › Birimi geri al | 0F veya 0C |
| W05 | Konum iznin zaten varsa uygulamayı arka plana al › Bileklikten havayı yeniden aç › Uygulamayı öne getir › Hava raporlarının başlangıç durumunu geri yükle | Önbellek kontrolü |
| M01 | Apple Music'te iki parçalık kuyruk başlat, sesi düşük tut › Bileklikte müzik ekranını aç ve başlık ile oynatma durumunu kontrol et | 25 veya AMS |
| M02 | Bileklikten duraklat › Devam ettir › Sonraki parça › Önceki parça › Sesi bir kademe artır › Sesi bir kademe azalt › Telefondan duraklatıp bilekliği kontrol et | 25/01–03 veya AMS |
| M03 | Oynatmayı sürdür › Huawei Health'i arka plana al › Bileklikten duraklat › Devam ettir › iPhone'u kilitle › Duraklat › Devam ettir › Kilidi açıp Huawei Health'e dön | iOS medya oturumu |
| M04 | Spotify'ı başlat › Bileklikten duraklat › Devam ettir › Sonraki parça › Ses artır › Ses azalt › Telefondan durdur | 25 veya AMS |
| M05 | YouTube'da oynatma listesi aç › Bileklikten duraklat › Devam ettir › Sonraki video › Ses artır › Ses azalt › Telefondan durdur | Kilitli oynatma destekleniyorsa M03 |
| M06 | Varsa müzik kontrolü anahtarını tersine çevir › Oynatma sırasında bilekliği dene › Anahtarı geri al › Müziği durdur ve ilk ses düzeyine dön | Anahtar olmayabilir |
| N01 | Bildirim sayfasını aç › Yalnızca test uygulamasının iznini tersine çevir › İçeriksiz yerel deneme bildirimi oluştur › İzni geri al › Aynı bildirimi tekrarla | ANCS veya uygulama |
| N02 | Kilit ekranında yerel test hatırlatıcısını bekle › Bileklikte aç › Bileklikten temizle › Telefonda silinme durumunu kontrol et | ANCS |
| N03 | İzinli test hattından gelen aramayı gözle › Bileklikten sessize al, varsa › İkinci test aramasını bileklikten reddet, varsa | Numarayı kaydetme |
| N04 | Takılı değilken sessize al ayarını tersine çevir › Geri al › Bağlantı kesilme uyarısını tersine çevir › Geri al | 02/08, 0B/03 |
| F01 | Sessiz bir ortamda bileklikten Telefonu bul başlat › Hemen durdur › Ekran kilitliyken tekrarla › Hemen durdur | 0B/01, 37/01 |
| F02 | Telefonun cihaz kartından Bilekliği bul başlat › Hemen durdur | 37/01 |
| F03 | iPhone Kamera'yı boş bir zemine doğrult › Bileklikte uzaktan deklanşörü aç › Bir deneme fotoğrafı çek › Kamera uygulamasını kapat | iOS veya BLE |
| A01 | Alarm listesini aç › Yeni tek seferlik, ileri saatli TEST alarmı ekle › Dakikasını değiştir › Devre dışı bırak › Yalnızca TEST alarmını kaldır › Listeyi yeniden oku | 08/01,03,08 |
| A02 | Yüklü kadranları listele › Başka bir yüklü kadrana geç › İlk kadrana dön › Bileklikten kadranı değiştir › Telefondan kontrol et › İlk kadrana dön | 27/01–03 |
| A03 | İsteğe bağlı, boş yer varsa ücretsiz bir kadranın ayrıntısını aç › Silme veya üzerine yazma gerektirmiyorsa yükle › Eski kadrana geri dön | 27, 2C |
| D01 | Kaldırınca uyandır ayarını tersine çevir › Bileğini kaldır › Ayarı geri al › Varsa zamanlama ekranını aç | 01/09 |
| D02 | Bilek seçimini değiştir › Geri al › Zaman biçimini değiştir, uygulamada varsa › Geri al › Mesafe birimini değiştir › Geri al | 01/1A,04, 0C/01 |
| D03 | Rahatsız Etmeyin sayfasını aç › Uyku modu sayfasını aç › Titreşim ayarını değiştir › Geri al › Varsa uygulama sırasını değiştir › Geri al | Uyarıları kapatma |
| D04 | Bileklikte parlaklığı bir kademe değiştir › Geri al › Ekran süresini değiştir › Geri al › Hep açık ekran durumunu kontrol et › Kart sırasını değiştir › Geri al | Yerel olabilir |
| H01 | Sağlık izleme sayfasını aç › Hareket hatırlatıcısını tersine çevir › Geri al › Aktivite hedefini aç › Hedefi değiştir, istersen › Geri al | 07/07,01 |
| H02 | Otomatik nabız ekranını aç › Varsa akıllı ve gerçek zamanlı mod arasında geçiş yap › Geri al › Nabız bölgeleri ekranını aç | 07/17,13,21 |
| H03 | TruSleep sayfasını aç › Otomatik SpO₂ sayfasını aç › Stres sayfasını aç › Duygusal durum sayfasını aç › Uyku solunumu sayfasını aç | 07/16,24, 20/09, 37 |
| H04 | Yalnızca başlangıçta kapalıysa TruSleep'i aç › Geri al › Başlangıçta kapalıysa otomatik SpO₂'yi aç › Geri al › Başlangıçta kapalıysa otomatik stresi aç, kalibrasyon istenirse atla › Geri al | İzleme boşluğu oluşturma |
| H05 | Bileklikte tek nabız ölçümü başlat › Bitince eşitle › Tek SpO₂ ölçümü başlat › Bitince eşitle › Tek stres ölçümü başlat › Bitince eşitle | Değerleri yazma |
| S01 | Adım kartını aç › Uyku kartını aç › Nabız kartını aç › SpO₂ kartını aç › Stres kartını aç › Egzersiz geçmişini aç › Ana ekrandan eşitle › Yeni veri yokken tekrar eşitle | 07, 17, 28, 2C |
| S02 | Ertesi sabah ilk eşitlemeyi yap › Uyku evrelerinin geldiğini kontrol et › Tekrar eşitle ve mükerrer kayıt kontrolü yap | 07/0C,0D, 2C |
| G01 | Bileklikten iç mekân yürüyüşü başlat › Duraklat › Devam ettir › Bitir › Normal antrenman olarak saklamak istiyorsan kaydet › Telefonda eşitle | 17/07,08 |
| G02 | Dışarıda güvenli bir yerde bileklikten yürüyüş hazırlığını aç › GPS durumunu gözle › Başlat › Duraklat › Devam ettir › Bitir › Kaydetmek istiyorsan kaydet › Telefonda eşitle | 18/01–03 |
| G03 | Telefonda egzersiz hazırlığını aç › Telefondan yürüyüş başlat › Bileklikte durum değişimini kontrol et › Telefondan duraklat › Devam ettir › Bitir ve eşitle | 18, 17 |
| L01 | Bileklikte zamanlayıcı başlat › Durdur › Kronometre başlat › Durdur › Feneri aç › Kapat › Nefes veya rahatlama ekranını aç | Yerel işlev kontrolü |
| L02 | Cihaz bilgilerini aç › Yazılım sürümünü görüntüle, güncelleme başlatma › Apple Sağlık bağlantı durumunu görüntüle, izin değiştirme › Başlangıç ayarlarını kontrol et | Uygulama veya iOS |
| R01 | Huawei Health'i arka plana al › Ekranı kilitle ve iki dakika bekle › Kilidi aç › Uygulamaya dön › Bir kez eşitle | Bağlantı sürekliliği |

### Sınırlar ve ikinci tur

- Birden fazla ayarı aynı anda oynatma. Konum, hesap, Apple Sağlık, döngü takibi, sağlık eşikleri, kişiler, ödeme, PIN, fabrika ayarı, firmware ve eşleşme değişiklikleri kapsam dışında. Uygulamada olmayan anahtarları var sayma. Ek menüleri yalnızca adlarıyla not al.
- Uygulamayı zorla kapatma denemesini **kayıt bittikten sonra** yap. Önce oynatma, duraklatma ve ses tuşlarını dene. Sonra uygulamayı tekrar aç ve bağlantıyı kontrol et. İşlem kapanınca Frida da ayrılır. Bu sonuç yalnızca görsel gözlemdir. Ekran kilidi, arka plan ve zorla kapatma ayrı koşullardır.
- Önce Huawei Health, daha sonra zaten bağlı olduğu cihazda Open Band 10 ile aynı hareketleri karşılaştır. İki uygulamayı aynı anda bağlama. Kayıt uğruna eşleşme değiştirme. İlk turda yeni komut gönderme. Bir adayı doğrulamak için iki ayrı deneyde aynı hareket, ters işlem, boşta kontrol ve ekranda beklenen sonuç aranır. Boyut benzerliği paket içeriğini kanıtlamaz.

## Kayıt aracı

Depo kökünde aşağıdaki komutlar **çevrimdışı** çalışır. İkinci komut yalnızca mevcut eski kayıttan yön ve komut sayılarını çıkarır. Ham dosyayı paylaşma.

```bash
python3 -B ios/mapping/record.py W
python3 -B ios/mapping/record.py --legacy /yerel/yol/huawei_ble.log
python3 -B ios/mapping/test_record.py
node ios/mapping/test_headers.js
```

**Sonraki oturumda canlı kayıt için** Frida ve frida-tools kurulu Python kullanılacak. Ayrı terminalde her seferinde bir blok çalıştır. Yerel araç yalnızca USB'de tek SE 2/3, iOS 17.6.1 ve zaten çalışan Huawei Health Europe için hazırlanmıştır. Uygulamayı açmaz, eşleştirme yapmaz. Bağlı olduğunu ekranda kontrol edip BAĞLI yazmadan kayıt başlamaz.

```bash
/home/mali/Projects/ipa-export/.venv/bin/python -B ios/mapping/record.py B --live
```

İlk eşitlemede iki yön görünürse sırayla B yerine W ve M kullan. Tek senaryo için örneğin M02 yaz. Her adımda Enter'a basıp hareketi yap. Sonuç için e çalıştı, h olmadı, k kısmi, ? belirsiz. Başlamadan a ile atla veya q ile bitir. Bir adım yarıda kalırsa önce ayarı geri yükle. Müzik kuyruğu gibi önceki koşulları tek senaryo öncesinde hazırla.

Araç dosyanın yolunu ekrana yazar. Özet almak için dosya adını gerçek adla değiştir.

```bash
python3 -B ios/mapping/record.py --report target/band-map/run-123.tsv
```

- TSV alanları geçen milisaniye, adım, olay ve sonuç veya yön + servis/komut + ilk çerçeve boyudur. TX uygulamadan yazma, RX uygulamanın karakteristik değerini okumasıdır. Aynı değer tekrar okunabilir. Yıldız boşta da görülen yön/komutu gösterir. Çizgi bu adımda başlık görülmediğini belirtir.
- Yalnızca FE86 üzerindeki FE01 ve FE02 başlıkları incelenir. Devam parçaları, ham paketler, anahtarlar, sağlık değerleri, bildirimler, konum, cihaz kimliği ve parça adları kaydedilmez. Aynı anda tek bileklik kullan. Başlık gözlemi radyo kaydı değildir. Önbellek, iOS servisleri ve uygulamanın askıya alınması gözlemi etkiler.
- İlk eski kayıt sayımında 78 farklı servis/komut çifti vardı. 0F/04 RX bir kez, 0F/0C TX ve RX ikişer kez görüldü. 25 servisi görünmedi. Bu kayıt belirli bir ayarı tek başına doğrulamaz.
- Sonraki uyarlama için her adıma ait sonuç, iki yöndeki sıra, boşta farkı, tekrarlanabilirlik ve Swift karşılığını kaydet. Hava için Sync.swift ve Health.swift, müzik için DirectBand.swift, kurulum için BandWire.swift, ayarlar için Dashboard.swift ve Sync.swift, kadran ve alarm için Device.swift, veri aktarımı için Sync.swift ve Health.swift incelenecek. Destek bitini doğrula, sentetik test ekle, yeni sürümde aynı adımı dene. Başlıktan şifreli alanların değeri çıkarılamaz.
- Referanslar [Huawei Band 10 Türkiye](https://consumer.huawei.com/tr/wearables/band10/), [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) ve [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterServiceSpecification/Specification/Specification.html).

### Hızlı tarama

B kontrolünden sonra `quick --live` seçeneği W01–W05 ve M01–M05 satırlarını gruplar. 5 saniyelik kısa başlangıç örneği alır. Sonu .0 olan kayıtlar birden çok hareket içerebilir. Bu kayıtlar aday bulmak içindir. Tek bir komutu doğrulamak için ilgili satır koduyla ayrı adım kaydı al.

### Wi-Fi kaydı

SE'nin SSH ana bilgisayar anahtarını doğrula. Yalnızca yerel SSH tüneli hazırken `--live --tunnel` kullan. Araç tünelin bilgisayardaki 127.0.0.1:37142 ucunu kullanır. Frida'yı yerel ağa açma. USB varsayılan yöntemdir.

### Band 10 ile ilk gözlemler

| Koşul | Uygulama düzeyinde gözlenen sıra |
|---|---|
| Hava raporlarını kapatıp açma | Her iki geçişte TX 0F/0C (52), RX 0F/0C (14) |
| Konum izni yokken hava ekranı | RX 0F/04 (53), 35 ms sonra TX 0F/0C (52), RX 0F/0C (14) |
| İzin verildikten sonra hava ekranı | RX 0F/04 → TX 0F/02 → 06 → 01 → 0A → 08 → 0B. Her gönderim için aynı komuttan yanıt görüldü. Toplam 3489 ms. |

Bu deneyde 0F/01 ve 0F/08 birer kez görüldü. 0F/0B ve 0F/0C içerikleri bilinmiyor. 0F/0C yalnızca bir açma kapama komutu olarak yorumlanamaz. Sayılar ölçüm sonucu veya başarı kodu değil, ilk çerçevenin bayt uzunluğudur.

İkinci ve üçüncü denemede yalnızca bileklikte hava ekranı yeniden açıldı. İkinci deneme W05.0 etiketiyle kaydedildi, arka plan testi yapılmadı. Aynı sıra 2879 ve 2223 ms sürdü. İlkinde Weather unavailable, tekrarlarda Refreshing weather info görüldü. Üçüncü denemede 0F/01, 0F/08 ve 0F/0B için 0x000186A0 alındı. Bu yanıtlar tahminin görüntülendiğini kanıtlamıyor. Çalışan bir ekran örneği görmeden bu sırayı üretim koduna aktarma.

Kayıt aracı artık 0F/01,05,08,09,0B,0C için yalnızca 14 baytlık açık yanıtın 7F/04 durum kodunu STATUS satırına ayrıca yazar. Diğer yanıtların içerikleri okunmaz.

Mali Huawei Health'i kapatıp tekrar açınca veriler göründü. Yeniden açılışın kendisi kayıt dışında kaldı. Saatlik ve günlük tahmin ekranda doğrulandı. Hava ekranı tekrar açıldığında ön planda 3012 ms, arka planda 3121 ms içinde aynı sıra ve üç başarı kodu görüldü. Başarı kodu ile ekrandaki sonucu ayrı değerlendir. Birimi değiştirip geri alırken iki kez 0F/05 (50), 0x000186A0 yanıtı ve bileklikte birim değişimi doğrulandı. Birim baytlarının değerleri kaydedilmedi.

`tour --live` seçeneği hızlı tarama için her özellik grubuna bir işaret koyar. Bir satırdaki her eylem yapılmış sayılmaz. Gerçekleştirilen eylemleri ve atlananları ayrıca not et.

## iPhone SE · iOS 17.6.1 · canlı karşılaştırma

Bu turda R01.0 işareti altında açık hava yürüyüşü hazırlığı ve ay kartı denendi. İç mekân yürüyüşü veya kaydedilmiş rota testi yapılmadı. D01.0 aralığında normal eşitleme görüldü. A01.0 ve M03.0 dâhil atlanan özellikleri bu tura dayanarak doğrulanmış sayma.

| Özellik | Ekranda görülen | FE86 gözlemi ve sınır |
|---|---|---|
| YouTube | Duraklatma, oynatma ve iki yönde ses çalıştı. Huawei Health uygulama değiştiriciden kapatıldıktan sonra da aynı sonuç alındı. | İlk denemede servis 25 görülmedi. Kapalı uygulama denemesi gözlemsel. AMS veya HID ayrımı yapılamadı. Sonraki video denenmedi. |
| Açık hava yürüyüşü | İki onaydan sonra simge ve konum görüldü. Telefon kilitliyken de konum bulundu. | Üç girişte RX 18/02 → TX 18/02 → TX 18/01 → RX 18/08 → RX 18/01 → TX ve RX 18/03. Çıkışlarda RX 18/02 ve RX 18/08. |
| Ay ve gelgit | Ay bilgileri görüldü. Gelgit yoktu. | Hava ekranı açıldığında normal 0F yenilemesi izlendi. Ayrı bir gelgit komutu belirlenemedi. Konum etkisi doğrulanmadı. |

GPS için üç istekte ilk 18/03 gönderimine kadar 2271, 2269 ve 2318 ms geçti. 14 gönderimde ilk çerçeve 123 bayt, yanıtlar 14 bayt. GPS yanıtlarının içeriğini kaydetmedik. 18/08 girişte ve çıkışta görüldü, ayrı bir 18/08 yazması görülmedi. Önceki kurulum kaydındaki 18/04, 18/06 ve 18/07 ile aynı işlevde olduğunu varsayma. Lisans başlıkları ve onaydan önceki kayıt yok. Kullanıcı adına otomatik onay gönderme.

Open Band 10 karşılaştırmasında Antrenmanlar → GPS → GPS bağlantı ayrıntıları listesini kullan. Önce 18/02 gelişini, sonra 18/01 yanıtını ve 18/03 gidişini karşılaştır. Bileklikte hiç simge çıkmıyorsa 18/02 öncesindeki oturum kurulumunu da incele. Konum iznini ve bileklikteki istemleri ayrı değerlendir. İlk istek gelmeden rota kaydı başlatma.

Beta 43'te simge görünmezken 19 paket onayı ve ekranda 109 baytlık TX 18/03 çerçeveleri görüldü. Sentetik testte tek nokta, 0xDF maskesi ve 244 bayt sınırında tüm alanlarla 123 bayt, hız ve hareket yönü geçersizken 109 bayt üretildi. Her ikisinde de koordinatlar ve doğruluk var. Boy tek başına gerçek alanları belirlemez. Aynı hazırlık ekranında dururken ve yürürken boyu ve simgeyi karşılaştır.

Beta 43 yürüyüş denemesinde 41 onay ve simgesiz hazırlık ekranı görüldü. Görünen 10 gönderimin 8'i 123 B, 2'si 109 B, tamamında 100000 yanıtı var. 123 B tek başına simgeyi açıklamıyor. Eski resmi kurulum başlıklarında RX 01/10 67 B → TX 01/10 179 B, TX 01/3F 58 B, TX 1A/05 66 B, TX 01/30 225 B, TX 01/35 50 B, TX 18/04 60 B, RX 18/04 14 B, RX 18/06 50 B, TX 18/07 73 B, TX 18/06 53 B, RX 18/07 14 B sırası var (arada diğer komutlar atlandı). İçerik ve GPS simgesine etkisi bilinmiyor. Beta 44 mevcut eşleşmede 01/10 istek ve yanıt alan numaralarını karşılaştırmaya yarar. İlk kurulum ve yeniden bağlantı farklı akışlardır.

## 17 Aralık 2026 · Beta 46 GPS doğrulaması ve ertelenen inceleme

Beta 45'te ön planda GPS simgesi görüldü. Kilitli denemede Bluetooth isteği ve yanıtı vardı, simge ancak uygulama ön plana geçince geldi. Beta 46'da Her Zaman ve Tam Konum desteği eklendikten sonra kullanıcı telefon kilitliyken GPS bulunduğunu doğruladı. Hesapsız eşleşme ve çalışan GPS akışı korunacak.

- Ön kurulumda 18/04 onayı, 18/06 isteği ve yanıtı, iki 73 B 18/07 gönderimi ve ikisinin de onayı görüldü. 18/07 içindeki iki 8 baytlık alan sıfır. Onay, alanların anlamını doğrulamıyor.
- +39,8 sn'de RX 18/02, BG START, BG FIRST UPDATE ve BG FIRST FIX görüldü. +40,1 sn'de 123 B 18/03 gönderildi ve onaylandı. +45,9 sn'deki ikinci paket de onaylandı. +51,6 sn'de RX 18/02 ve BG STOP, +51,7 sn'de RX 18/08 görüldü. Çıkışta TX 18/02 yok. Bu örnekte geç 0001E465 görülmedi.

### Daha sonra incelenecek iki konu

1. **PhoneInfo tekrarı.** Beta 45'te altı 01/10 yanıtı, Beta 46'da görünen bölümde birden fazla 90 B yanıt ve başarı kodları var. Resmî olağan oturumda iki 179 B yanıt var. Beta 46 ekranı oturumun başını içermiyor. Sonraki onaylı testte baştan itibaren istekleri ve durum yanıtlarını ayrı say. Alan kimliklerini karşılaştır. Tekrarın nedeni bilinmiyor.
2. **18/03 sıklığı.** Beta 46 hazırlık örneğinde iki gönderim arası 5,8 sn. Resmî uygulamada yaklaşık 1 sn. Tanılama listesi dolunca eski 18/03 satırlarını önce eliyor. İki görünür satır gerçek gönderim sıklığını kanıtlamıyor. Sonraki onaylı testte hareketli ve hareketsiz durumda iOS konum bildirimlerini, filtreyi geçen örnekleri, gönderim ve onay sayılarını ayrı ölç. Koordinat saklama. Ölçümden önce gönderim zamanlamasını değiştirme.

## 17 Aralık 2026 · Beta 47 ve Beta 48 hava durumu

Beta 47'de kullanıcı hava raporlarını kapatıp açmanın gerçek bileklikte çalıştığını doğruladı. Ay evresi vardı, aydınlanma yüzdesi, döngü günü ve gelgit görünmüyordu.

Resmî uygulamanın W03.1 gözleminde ay ışığı ve döngünün 9. günü görüldü. Ayrı HWAesGcm örneğinde 0F/08 şeması 694 B. 81 içindeki 24×82(12) saat kaydı 03/04/05, 90 içindeki 8×91(42) gün kaydı 12/13/14/15/16/17/1A/1B/1E içeriyor. Ay yüzdesi ve gününe özel ek alan yok. Bilekliğin bunları tarih ve ay alanlarından türettiği önceki yorum, yalnızca alan uzunluklarının tutulduğu bu kayıttan kesinleştirilemez. 0F/01 içinde 0D:4 anlamı bilinmiyor. 17 adet TX 0F/0B başlığı 49 B, şifresi çözülen örnek 81:0. Dolu kıyı kaydı yok.

Beta 48 saatlik paketleri güneş ve ay desteklendiğinde 03/04/05 ile sınırlar. 24 saat ve sekiz günlük tüm olaylar varsa sentetik test 694 B üretir. Ayın doğmadığı veya batmadığı bir gün için saat uydurulmaz. Bileklikten yenileme sonrasında 0F/0A, 0F/08 uzunluğu, 91 alanları ve 1A+1B+1E sayısını kontrol et. Yerleşik gösterimi özet bildiriminden ayrı doğrula. Yeni cihaz kaydı veya eşleşme geçişi için Mali'nin onayını bekle.

## 17 Aralık 2026 · Beta 49 hava akışı

Beta 48'de kullanıcı Hava durumu ayrıntılarında Ay doğuş/batışından sonra yüzde, gün ve gelgit görmedi. Kod bu bilgileri ayrı bir bölümde gösteriyordu. Beta 49'da açık gelen ayrıntıların içine alındı. Bilekliğin yerleşik Ay ekranı ayrıca doğrulanmalı.

- W02.2, W03.1 ve W05.1 akışlarındaki başarılı 0F sırası 02, 06, 01, 0A, 08, 0B. Elle gönderim dahil tekrarlar kaldırıldı. 05 ve 09 her yenilemede gönderilmez. 01/03 yetenek kontrolü oturum başına bir kez yapılır.
- HWAesGcm kaydında 02, 06 ve 0A istekleri 01:1. Değeri tutulmadığından Beta 49 sıfır dener. 01 içindeki 0D:4 değeri ve anlamı doğrulanmadığı için eklenmedi. Rüzgâr yalnızca 81 içinde gönderilir. Hava ayrıntıları telefonda korunur. HiChain oturumuyla AES-GCM devam eder. Günlüklerde anahtar ve kişisel veri tutulmaz.
- Saatlik deniz seviyesi Open-Meteo Marine üzerinden gelir. İzmir ve Ankara örneklerinde hava verisiyle sekizer günlük 694 B üretildi. Ay değerleri yerelde hesaplandı. Kıyıda üç dönüm noktası bulundu, iç kesimde bulunmadı. Bunlar iPhone'daki hesaplama testleridir. Kıyı için 0F/0B içeriği henüz bilinmiyor.

### Beta 49 · Bileklik testi ve ertelenen karşılaştırma

Mali'nin bileklikte gördüğü güncel sıcaklık, bugünün en yüksek ve en düşük sıcaklıkları ve UV indeksi korunuyor. Önceden görünen saatlik sıcaklıkların tamamı ve sonraki günlerin tahminleri kayboldu. Güneş ve Ay doğuş/batış bilgileri var. Ters görünen sıranın etiketlerden mi, saat değerlerinden mi kaynaklandığı doğrulanmadı. Evre “İlk dördün”. Ay ışığı yüzdesi ve döngü günü hâlâ görünmüyor. Bu turda gelgit ayrıca doğrulanmadı.

Öncelik saatlik ve günlük tahminleri geri getirmek. Mali SE'deki Huawei Health bağlantısını teyit edip kayda onay verince bilekten yenilemeyi ekran sonucuyla birlikte karşılaştır. 0F/02, 06 ve 0A sorgu ve yanıtlarını, 0F/01 içindeki 0D alanının varlığını, 0F/08 saat/gün sayılarını, zamanların sırasını ve 0F/0B listesinin doluluğunu kontrol et. Ham paket, anahtar, konum veya kişisel veri kaydetme. Beta 48 ve 49 farklarını tek tek sınayarak ilerle. Tek gönderimin soruna yol açtığı henüz kanıtlanmadı. Başarı ölçütü bilekte aynı yenilemede hem saatlik hem gelecek günlerin sıcaklıklarının görünmesi. Ay ve gelgit alanlarını ayrıca doğrula.

14 Pro Max ekran kontrolü (Beta 49) — 0F/02,06,01,0A,08,0B sırasıyla 3,3,41,3,694,2 B. 0A yanıtı 00000003. İlk 91 içinde 12/13/14/15/16/17/1A/1B/1E var. 1A+1B+1E 8/8. Bu kod yolunda 694 B, 24 saat ve sekiz tam günlük kayda karşılık geliyor. exchange yanıt aldı, bilekliğin veriyi gösterdiğini kanıtlamıyor. Telefonda sekiz günlük sıcaklıklar, Ay yüzdesi ve döngü günü var. Yakın deniz verisi yok. 0F/01 boy farkında şehir adının bayt uzunluğunu ayrı tutunca resmî örnekteki 0D:4 alanı (başlıkla 6 B) kalıyor. Etkisi bilinmiyor.

SE ile sıfırlama sonrası C01.1 gözlemi — kurulumda TX 0F/05 ve 0F/09 (50 B) onaylandı. Yaklaşık 1,6 sn sonra RX 0F/04 geldi. İstekten son onaya 2046 ms içinde TX 02,06,01,0A,08,0B birer kez görüldü. 01 (99 B), 08 (ilk çerçeve 244 B) ve 0B (49 B) için 000186A0 alındı. Bunlar BLE başlık ölçüleri. Bu oturumda 08 toplam içerik uzunluğu ölçülmedi. Kurulumdaki 05 ve 09'un sonraki yenilemelerde gerekli olup olmadığı bu gözlemden çıkmaz.

W03.1 — Bilekten yenileme isteğiyle son onay arasında 3237 ms geçti. 0F/02,06,01,0A,08,0B tek tur, 01/08/0B başarı kodları 000186A0. 05 ve 09 tekrarlanmadı. Mali bileklikte gelgit dışındaki tüm bilgileri doğruladı. Önceki P01.1 ve P02.1 kayıtlarında iki olağan bağlantının ikisinde de 05 ve 09 birer kez onaylandı. Bu başlıklar değerleri göstermiyor.

Beta 50 denemesi — Desteklenen 05 ve 09 komutlarını ilk hava gönderimi öncesinde bir kez uygula. Eski Celsius 00 ve WeatherStart 03 değerlerini kullan. Bilekten yenileme ve elle gönderim aynı tek turda kalır. Önce 05/09 yanıtlarını, ardından ikinci yenilemede tekrarlanmadıklarını ve bileklikte görüntülenen sıcaklıkları, Ay yüzdesini ve günü kontrol et. Sorun sürerse 0F/01 içindeki 0D:4 ve tahmin zamanlarını ayrıca incele. Gelgit için dolu örnek hâlâ yok.

Çeşme kıyı simülasyonu, W03.1 — Mali gelgit, Ay, Güneş ve tahmin bilgilerinin birlikte göründüğünü doğruladı. 0F/04 isteği ile son onay arasında 4334 ms. TX 02/06/01/0A/08/0B ilk çerçeveleri 50/50/94/50/244/244 B. 01/08/0B yanıtları 000186A0. İç kesimde 0B tek çerçeve 49 B idi. 244 B yalnız ilk çerçeve boyu, gelgit alanlarının şeması bu ölçümden çıkarılamaz.

İkinci Çeşme yenilemesi — 0F/04 ile son onay arası 4025 ms. 01, 08 ve 0B için 000186A0. W03 kaydındaki WEATHER satırlarında frames çerçeve sayısı, body çerçeve başlıkları ve CRC çıkarıldıktan sonraki toplam bayttır. Servis ve komut dahildir. Devam parçalarında yalnız uzunluk, tür ve sıra bilgisi okunur.

| Komut | Çerçeve | Ölçülen gövde | Aynı GCM düzeni varsayımıyla açık veri |
|---|---:|---:|---:|
| 0F/01 | 1 | 88 B | 47 B |
| 0F/08 | 4 | 736 B | 694 B |
| 0F/0B | 5 | 1063 B | 1021 B |

Çeşme test ekranı 13.37'de iki alçak su (02.28 −0,01 m ve 15.13 −0,04 m) ile iki yüksek su (08.28 +0,04 m ve 21.54 +0,03 m) gösterdi. Saat ve yükseklikler fotoğraftan okundu. Bu kayıt alanların sırasını, ölçeğini, işaret kodlamasını, gün sayısını veya grafik için ara örnek gönderilip gönderilmediğini doğrulamıyor. Sonraki hedef dolu 0F/0B için yalnız alan türleri, uzunluklar ve tekrar sayılarını doğrulamak. Eşleşmeyi koru.

### 17 Aralık 2026 · Dolu 0F/0B yapısı

Çeşme testinde bilekte gelgit yeniden görüldü. TX 0F/08 sonrasında 1021 baytlık adayın yalnız TLV başlıkları sayıldı. 0F/0B gövdesi 1063 B, beş çerçeve, yanıt 000186A0. Alanlar onaltılık, uzunluklar ondalık bayt.

```
81(1018)
  82(507) → 03(7), 84(495) → 33 × 85(13) {06(4), 07(1), 08(2)}
  82(505) → 03(5), 84(495) → 33 × 85(13) {06(4), 07(1), 08(2)}
```

Her 85 başlığıyla 15 B. 33 × 15 = 495. İki grup başlıklarıyla 510 + 508 = 1018. Dış başlıkla 1021 B. Sentetik denetim test_tide_shape.js. İki grubun neyi temsil ettiği bilinmiyor. 06 zaman, 07 yüksek/alçak su türü ve 08 işaretli yükseklik adayları. Birim ve kodlama doğrulanmadı. 13.40 Ebb tide gözlemi 08.28 yüksek su ile 15.13 alçak su arasındaki çekilmeyle uyumlu. Bilekliğin bu durumu kendisinin hesaplayıp hesaplamadığı bilinmiyor. Sonraki denemede alanları ekran saatleri ve seviyelerle cihaz üzerinde karşılaştırıp yalnız eşleşme sayılarını kaydet. Gerçek adları, konumları ve ham değerleri dışarı aktarma.

### Çeşme · Dört gelgit noktasının karşılaştırması

Yeni RX 0F/04, TX 0F/0B (5 çerçeve, gövde 1063 B), RX 000186A0 görüldü. Bileklik yenileme yapılmadığında da gelgit grafiğini gösteriyor. Grafiğin görünmesi tek başına yeni veri alındığını veya hangi süreyle tutulduğunu göstermez.

İlk 82 grubunda 06 dört bayt büyük uçlu Unix saniyesi olarak UTC+3 ile dakikaya indirildiğinde 4/4 saat eşleşti. 07 için 01 alçak, 02 yüksek su 4/4. 08 için büyük uçlu işaretli 16 bit santimetre 4/4, iki negatif değer dahil. Eşleşme dakika çözünürlüğünde. İkinci 82 grubunda aynı dört saatten hiçbiri eşleşmedi. 03 alanının anlamı ve ikinci grubun ekranda nasıl seçildiği açık. Karşılaştırma yalnız bu gün ve şema için geçerli. Kaynak değerleri yerine eşleşme sayıları kaydedildi. Sentetik sınama test_tide_match.js.

Mali'nin ekran sırası — yer, simge ve açıklama, sıcaklık, bugünün en yüksek ve düşük sıcaklığı, UV ve yenileme zamanı. Ardından saatlik tahminler ve bugün dahil yedi günlük görünüm, Güneş ve Ay doğuş/batışı, Ay evresi, aydınlanma yüzdesi, döngü günü ve tek gelgit grafiği geliyor. Sağa/sola kaydırınca ikinci grafik açılmıyor. Sekiz günlük paket ile yedi günlük görünümü ayrı değerlendir.

Alsancak 13.48 — Fotoğrafta konum ve yenileme doğrulandı. Dört gelgit saati ve seviyesi Çeşme ile aynı. Yeni RX 0F/04 sonrasında 0F/01 gövdesi 89 B, 08 gövdesi 736 B, 0B gövdesi 555 B (üç çerçeve), üç başarı yanıtı. Tek 82 grubu, 03 uzunluğu 7 B, 33 kayıt, 10 ayrı yerel gün. Hesaplanan açık boy 513 B. Çeşme ile fark 508 B, ikinci grubun başlık dahil boyuna eşit. Konum değişimi sırasında ayrı ölçülen iki grupta da aynı 10 gün var. Tek gruplu gönderim kabul edildi. Fotoğraftaki değerlerin bu pakette bulunması ve 03 alanının anlamı ayrıca sınanmalı.

Alsancak tekrar ölçümü — RX 0F/04 ardından 0F/0B üç çerçeve, 555 B gövde, 000186A0. Tek gruplu 513 B şemada fotoğraftaki saat, tür ve işaretli santimetre eşleşmeleri sırasıyla 4/4, 4/4 ve 4/4. Önceki grafikle aynı dört nokta yeni pakette de var. Bilekliğin hangi kopyayı çizdiği ve kalan 29 kaydın aynı olup olmadığı bilinmiyor. Bir sonraki kontrol için farklı saat ve seviyeler veren daha uzak bir kıyı tercih et.

Saint-Malo 13.53 — Bileklikte şehir doğrulandı. 0F/01 gövde 91 B, 08 gövde 736 B, 0B gövde 588 B (üç çerçeve), üç başarı yanıtı. Tek 82 grubu, 03 uzunluğu 10 B, 35 kayıt ve UTC+3 ile 10 gün. 17 Aralık için UTC+1 ve UTC+3 ile dörder kayıt, tamamında mutlak yükseklik en az bir metre. Sayılar saat dilimini ayırt etmiyor. Görselde 03.48 +2,59 m, 09.55 −2,60 m, 16.00 +2,85 m, 22.11 −3,09 m. Sentetik test iki saat dilimini ayrı sınar.

Saint-Malo tekrar ölçümü — Yeni 0F/04 sonrasında tek grup, 0F/0B üç çerçeve, 588 B gövde ve 000186A0. 546 B açık şema. Paket zamanları UTC+3 ile ekrandaki dört dakikaya uydu. UTC+1 ve UTC ile sıfır eşleşme. SE test sırasında UTC+3 idi. Alçak 01 ve yüksek 02 türü 4/4, işaretli büyük uçlu santimetre 4/4, −309 cm dahil. Bu gözlem saat dilimi dönüşümünü hangi cihazın yaptığına karar vermez. 03 içeriği ve ikinci grubun anlamı hâlâ açık.

### 17 Aralık · Ay ekranı

Fotoğrafta ilk dördün, %52, döngü günü 9. Güneş doğuş/batış 08.18 / 17.48. Ay batış 00.44 solda, doğuş 13.04 sağda. İlk ölçümde 0F/01 içindeki 0D sıfır. 0F/08 içinde sekiz 1E de 1–8 aralığında, üç farklı değer ve yalnız iki adet +1 geçişi. Bu örnekte 1E doğrudan yüzde ya da artan döngü günü olamaz. İkinci 0F/04 ilk gönderim bitmeden geldi, 0B hâlâ Saint-Malo boyutunda. İlk veriyi fotoğraftaki konuma bağlama. İkinci ölçümde dört saatin de eşleşmesini ara.

İkinci Ay ölçümü — Bir 0F/04, 01/08/0B için başarı. 01 ve 0B gövdeleri 91 ve 588 B, Saint-Malo denemesiyle aynı uzunlukta. Şehir adı okunmadı. 0D yine sıfır. İlk günlük kayıt bugüne ait ve 1E=04. Saatlik 24 kayıt gönderimin yapıldığı saatten sonraki saatte başlıyor ve birer saat aralıklı. Open Band 10 startHour hava kaynağının güncel saatini aşağı yuvarlıyor. Fotoğraftaki dört saat UTC+3 ve dakika kesme ile eşleşmedi. Konum ve ekrandaki güncel saatler teyit edilmeden bu ölçümle alan sırası veya evre kodu değiştirilmemeli.

Mali ikinci yenileme sonrasında bileklikte Saint-Malo yazdığını doğruladı. Önceki dört saat ve ilk dördün fotoğrafı ikinci gönderim için referans alınmamalı. 1E=04 kodunu ilk dördünle eşleştirmek için kanıt yok. Konum simülasyonunun durması hava kartının hemen değişeceğini garanti etmiyor.

Mali ilk iki fotoğrafın Saint-Malo seçiliyken çekildiğini teyit etti. Fotoğraftaki Güneş aralığı 570 dakika. [Timeanddate Saint-Malo](https://www.timeanddate.com/astronomy/%406454049) 17 Aralık 2026 için 497 dakika veriyor. Sabit saat dilimi farkı bu süreyi değiştiremez. Şehir etiketi ve astronomi ekranı farklı zamanlarda güncellenmiş olabilir. Sonraki ölçüm aynı yenilemede Güneş ve Ay çiftlerini bağımsız kontrol eder. İlk dördün ile 04 eşlemesi açık kalıyor.

### 17 Aralık · Saat değişiminden sonraki Saint-Malo kontrolü

Mali yenileme sonrasında aynı şehir adını doğruladı. 14.05 turunda tek 0F/04, 01/08/0B gövdeleri 91/736/588 B ve üç 000186A0 yanıtı kaydedildi. 0D yine sıfır. 24 saatlik dizi 13.59 turunda sonraki saatte, 14.05 turunda içinde bulunulan saatte başladı. İki turda da ilk saat Türkiye saatiyle 14. Bu gözlem her zaman bir saat ileri kaydırmayı desteklemiyor. Günlük kayıtlar 24 saat aralıklı. İlk kayıt tam saat başında, ilk saatlik kayıttan farklı.

16 ve 17 alanları UTC+1 ile [Saint-Malo](https://www.timeanddate.com/astronomy/%406454049) için 08.55 ve 17.12 değerlerinin beşer dakika içinde. Gün uzunluğu da 497 dakikaya beş dakika içinde uyuyor. Fotoğraftaki 08.18 ve 17.48 ise [Salihli için 17 Aralık tablosuyla](https://www.dayeku.com/en/time/turkey/salihli/) aynı. Fotoğraftaki şehir adı Saint-Malo olarak teyit edildi. Bu farkın kaynağı belirlenmedi. Konum önbelleği ve bilekliğin ayrı hesap yapması olasılıkları açık.

1A, 1B'den önce. UTC+1 ile 13.04 doğuş ve 00.48 batış çiftinden yalnız biri on dakika içinde uydu. Saatleri gün bilgisini atarak karşılaştırmak gece yarısını aşan bir çifti yanlış yorumlatabilir. test_moon_checks.js önceki günün batışını, aynı gün içindeki batışı ve ertesi güne taşan batışı ayrı sınar. Tarih yoksa veya iki kez geçiyorsa bu tarihe özgü karşılaştırmayı reddeder.

Beta 48 ile 49 arasındaki Health.swift farkında forecastPacket değişmedi. Sync.swift içinde kurulum, sorgular, komutların önbelleğe alınması ve tekrarlar değişti. currentPacket içinden bazı isteğe bağlı alanlar çıkarıldı. Bu karşılaştırma tek başına saatlik ve günlük tahminlerin kaybolma nedenini kanıtlamaz.

### Saint-Malo · 14.07 ve 14.08 kontrolleri

İki turda da 0F/01, 08 ve 0B için 000186A0 alındı. Tekrarlanan fotoğraflarda 08.18, 17.48, 00.44, 13.04, ilk dördün, %52 ve 9. gün değişmedi. Aynı zaman aralığında 08'in ilk günlük 1A değeri 17 Aralık 13.04, 1B değeri 18 Aralık 02.00 referansına ±10 dakika içinde uyuyor (Fransa yerel saati). 1B, 17 Aralık 00.48 ile uyuşmuyor. Kaynak [Saint-Malo Ay tablosu](https://www.timeanddate.com/astronomy/%406454049). Bu yüzden fotoğraftaki 00.44 değerini bu paketin ilk satırındaki 1B ile açıklayamayız.

Son turda 8/8 günlük 12 zamanı 06.00 UTC, yani Saint-Malo 07.00 ve Türkiye 09.00. Bu saatlerden hangisi esas alınıyor tek bölgeyle belirlenemez. 24 saat tam saat başlarında Türkiye saatiyle 14.00'ten itibaren sıralı. 8/8 Ay doğuşu satır tarihinde, 8/8 batış takip eden takvim gününde, her çift dakika hassasiyetinde ve 0 < batış − doğuş < 24 saat. 7/7 geçişte batış sonraki doğuştan önce. Ay batışını her tarihte bir gün ileri kaydırma kuralı çıkarma. Aynı gün doğuştan sonra batış, eksik olay ve saat değişimi ayrıca ele alınmalı.

Çevrimdışı kontrol için ios/mapping içinde `node compare_forecast.js` çalıştır. Swift'in mevcut forecastPacket, Wire.tlv ve Lunar işlevleri sentetik saatler ve örnek şehir merkeziyle kullanılır. İki örnek de 694 B üretir. 8/8 doğuş aynı tarihte, 0/8 batış doğuştan sonra. Yalnız bellekteki kopyaya takip eden günün batışları yazılınca sıralama 8/8, geçişler 7/7 olur. İlk batış referanstan yaklaşık 11 dakika sonra, ölçümdeki ±10 dakika aralığının dışında. Bu fark gerçek Huawei Health zamanına göre ölçülmedi. 1E de ilk gün 04 ile eşleşmedi. Uygulama değiştirilmedi. Bu bulgular saatlik ve günlük ekranların kaybı ya da yüzde ve döngü gününün kaynağı hakkında nedensellik göstermiyor.

### Bileklikte hava kartını açma ve yeniden bağlantı

Mali'nin cihazı hava kartı açıldığında kendiliğinden yeniliyor. Ayrı yenile düğmesi yok. Kartı açarak yenileme öncesi değeri okumaya çalışma. Bağlantının etkisini ölçerken önce kayıt hazır olmalı. Bağlantı sonrası kartı açmadan bekle, ardından kartı bir kez açıp ayrı 0F/04 isteğini kontrol et.

Önceki P01 ve P02 kayıtlarında TX 0F/05 ile TX 0F/02 arasında sırasıyla 10,446 ve 10,663 saniye var. Bu aralıkta RX 0F/04 görülmedi. P02 gönderimi IDLE satırlarında kaldığından aşama etiketine göre kesmek gönderimi kaçırır. Her iki turda iki 18/07 onayı da 0F/02 öncesinde. Bu sıra tek başına hangi komutun astronomi ekranını güncellediğini göstermiyor.

14.11 turunda Bluetooth'un kapanıp açıldığı an kaydedilmedi. Kartı açınca bir RX 0F/04 ve tek 02/06/01/0A/08/0B turu görüldü. 01/08/0B onayları başarılı. Önceki ölçümle ortak 83 tahmin kontrolü aynı sonucu verdi. Bu, paketlerin bayt bayt eşit olduğunu veya ilk bağlantı anında ne gönderildiğini göstermez.

### 17 Aralık · Kesinleşen `18/07`, `0F/01`, `0F/08`, `0F/0B` ve Beta 51

- **SE bellek ve pasif bağlantı kaydı (`com.aspiegel.health`, `SHDevice.SHDWeatherDeviceMgr`, `HWAesGcm`):**
  - **`18/07` (26 B plaintext):** `01:4` (BE Unix sn), `02:8` (**LE IEEE-754 `Double` enlem**), `03:8` (**LE IEEE-754 `Double` boylam**). Saint-Malo hava kartında bileklikteki Güneş/Ay saatlerinin (`08:18`, `17:48`, `13:04`, `00:44`), %52 aydınlanmanın ve 9. günün Salihli'ye uyması, bağlantı anında `18/07`'ye gerçek konumun gönderilmesiyle açıklandı (`check_sky.py` 4/4 eşleşti).
  - **`0F/01` (`getTodayWeatherTLV:::`):** `81(7){02:1,03:2}, 85(6){06:1,07:1}, 08:N, 09:1, 0A:1, 0C:4, 0D:4, 0F:1`. `0D` alanı basınç/nem/hissedilen dolu olsa bile her zaman `0x00000000` (4 B) gönderilir.
  - **`0F/08` (`getForecastWeatherTLV:::`):** `1E` ay evresi kodu 1..8 tablosuyla birebir doğrulandı (`WaxingGibbous = 0x04`, `Full = 0x05`, `WaningGibbous = 0x06`). Her günde `moonSet > moonRise` (`0 < moonSet - moonRise < 24h`, ertesi takvim gününe taşsa bile).
  - **`0F/0B` (`getTideInfoTLV:` / `getTideStationNameData:`):** `81 → 82 → 03 (UTF-8 stationName) + 84 → N × 85 { 06:4 BE Unix sn, 07:1 (01=low, 02=high), 08:2 BE signed Int16 cm }`; en fazla `maxTideStation = 5` grup; kıyı dışında `[0x81, 0x00]`.
- **Beta 51 (`ios/`):** `18/07` LE `Double` `(lat, lon)` (bağlantıda ve hava yenilemesinde), `0F/01` `0D=0`, `0F/08` doğuştan sonraki Ay batışı (`rise < set`) ve `0F/0B` dolu kıyı gelgit paketi (Open-Meteo Marine 7 gün) eklendi. `./ios/tests/run.sh`, `compare_forecast.js` (`riseBeforeSet: 8/8`, `setNextDay: 8/8`), Beta 51 IPA derlemesi ve LAN sunucusu (`X-BandRoute-Build: 51`, SHA-256 birebir) geçti.
