# Band 10 protokol haritası

[English](README.md) · **Türkçe** · [iPhone kılavuzu](../i18n/README.tr.md)

Tablodaki aday komutlar araştırma amaçlıdır. Doğrulanan paketler için [hava durumu protokolüne](../../docs/weather-protocol.md) bak. Yalnızca mevcut bağlantıyı kullan. Test için sıfırlama, eşleşme kaldırma veya anahtar aktarımı yapma.

## Hazırlık

1. Test telefonunda Huawei Health → Cihazlar → Band 10 kartında **Bağlı** yazdığını kontrol et. Bağlıysa test boyunca diğer istemcilerden eşitleme başlatma. Telefonu USB'de tut. Uygulamayı ön planda bırak. Menü adları bölge, uygulama ve firmware sürümüne göre değişebilir.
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

**Canlı kayıt için** Frida ve frida-tools kurulu Python kullanılacak. Ayrı terminalde her seferinde bir blok çalıştır. Yerel araç yalnızca USB'de tek SE 2/3, iOS 17.6.1 ve zaten çalışan Huawei Health Europe için hazırlanmıştır. Uygulamayı açmaz, eşleştirme yapmaz. Bağlı olduğunu ekranda kontrol edip BAĞLI yazmadan kayıt başlamaz.

```bash
python3 -B ios/mapping/record.py B --live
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

Test telefonunun SSH ana bilgisayar anahtarını doğrula. Yalnızca yerel SSH tüneli hazırken `--live --tunnel` kullan. Araç tünelin bilgisayardaki 127.0.0.1:37142 ucunu kullanır. Frida'yı yerel ağa açma. USB varsayılan yöntemdir.
