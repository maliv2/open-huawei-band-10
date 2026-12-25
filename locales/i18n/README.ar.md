<div dir="rtl">

# الترجمات (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **العربية**

تتشارك التطبيقات الثلاثة (**Linux** و**iPhone** و**Android**) مجلد `locales/` الوحيد هذا.
يمكنك إضافة لغة جديدة لجميع المنصات دفعة واحدة بإضافة **ملف JSON واحد فقط**، دون تعديل أي شيفرة Rust أو Swift أو Kotlin.

## اللغات المدمجة

| الرمز | اللغة | الاتجاه |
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

## إضافة لغة جديدة

1. انسخ `locales/en.json` إلى `locales/<code>.json` باستخدام رمز لغة BCP-47 (مثل `locales/nl.json` أو `locales/pl.json` أو `locales/pt-BR.json`).
2. حدّث قسم `_meta` في أعلى الملف:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - يجب أن يطابق `code` اسم الملف (`nl.json` ← `"nl"`).
   - يظهر `name` في قائمة اختيار **اللغة** داخل التطبيق.
   - تكون قيمة `direction` إما `"ltr"` أو `"rtl"`.
3. ترجم القيم داخل `"strings"`:
   - أبقِ المفاتيح (الجهة اليسرى) كما هي.
   - حافظ على العناصر المرقّمة مثل `{0}` و`{1}` و`{2}` (يمكن إعادة ترتيبها وفق قواعد لغتك).
   - أي مفتاح مفقود أو فارغ يعود تلقائياً إلى الإنجليزية.
4. تحقق من صحة الملف:
   ```sh
   python3 scripts/check-locales.py
   ```
5. أعد بناء أي منصة:
   - **Linux:** الأمر `cargo build --locked` (يدمج `build.rs` جميع ملفات `locales/*.json` تلقائياً).
   - **iPhone:** يضمّن Xcode و`./ios/build-linux.sh` مجلد `locales/` تلقائياً.
   - **Android:** ينسخ Gradle ملفات `locales/*.json` إلى `assets/locales/` تلقائياً.

</div>
