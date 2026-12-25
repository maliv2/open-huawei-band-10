# Çeviriler (`locales/`)

[English](../README.md) · **Türkçe** · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Üç uygulamanın tamamı (**Linux**, **iPhone** ve **Android**) bu tek `locales/` klasörünü kullanır.
Herhangi bir Rust, Swift veya Kotlin kodu değiştirmeden yalnızca **tek bir JSON dosyası** ekleyerek üç platforma birden yeni dil desteği ekleyebilirsiniz.

## Dahil edilen diller

| Kod | Dil | Yön |
|---|---|---|
| `en` | English | LTR |
| `tr` | Türkçe | LTR |
| `de` | Deutsch | LTR |
| `es` | Español | LTR |
| `fr` | Français | LTR |
| `it` | Italiano | LTR |
| `pt` | Português | LTR |
| `ru` | Русский | LTR |
| `zh` | 简体中文 | LTR |
| `ja` | 日本語 | LTR |
| `ko` | 한국어 | LTR |
| `ar` | العربية | RTL |

## Yeni bir dil ekleme

1. `locales/en.json` dosyasını BCP-47 dil koduyla kopyalayın (örneğin `locales/de.json`, `locales/fr.json`, `locales/es.json` veya `locales/pt-BR.json`).
2. Dosyanın üstündeki `_meta` bölümünü güncelleyin:
   ```json
   "_meta": {
     "code": "de",
     "name": "Deutsch",
     "english_name": "German",
     "direction": "ltr"
   }
   ```
   - `code` değeri dosya adıyla aynı olmalıdır (`de.json` → `"de"`).
   - `name` değeri uygulama içi **Dil** seçicisinde görünür.
   - `direction` değeri `"ltr"` veya `"rtl"` olmalıdır.
3. `"strings"` içindeki değerleri çevirin.
   - Sol taraftaki anahtarları değiştirmeyin.
   - `{0}`, `{1}`, `{2}` gibi numaralı yer tutucuları koruyun; dilinizin söz dizimine göre sıralarını değiştirebilirsiniz.
   - Eksik veya boş bırakılan anahtarlar otomatik olarak İngilizceye düşer.
4. Dosyanızı doğrulayın:
   ```sh
   python3 scripts/check-locales.py
   ```
5. İstediğiniz platformu yeniden derleyin:
   - **Linux:** `cargo build --locked` (`build.rs` tüm `locales/*.json` dosyalarını otomatik gömer).
   - **iPhone:** Xcode ve `./ios/build-linux.sh` `locales/` klasörünü otomatik paketler.
   - **Android:** Gradle `locales/*.json` dosyalarını otomatik olarak `assets/locales/` içine kopyalar.
