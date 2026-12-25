<div dir="rtl">

# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · [日本語](linux.ja.md) · [한국어](linux.ko.md) · **العربية** · [نظرة عامة](README.ar.md)

## البدء السريع

ستحتاج إلى سوار Huawei Band 10 وحاسوب Linux يدعم Bluetooth LE. هذا المشروع مستقل وغير تابع لشركة Huawei.

1. **ثبّت التطبيق.** حمّل حزمة Ubuntu 24.04 (`.deb`) أو أرشيف Linux x86_64 (`.tar.gz`) من [الإصدارات](https://github.com/maliv2/open-huawei-band-10/releases/latest)، ثم ثبّت `.deb` أو استخرج الأرشيف وشغّل `huawei-band-linux`.
2. **أقرِن في Linux.** افتح إعدادات البلوتوث وأقرِن Band 10 مع التأكد من فتح سلسلة مفاتيح النظام.
3. **أكّد على معصمك.** اختر **السوار ← الإقران عبر HiChain**، أدخل الطول والوزن وتاريخ الميلاد والجنس وأكّد الطلب على السوار. يحفظ التطبيق المفتاح ويعيد الاتصال تلقائياً.
4. **اختر «مزامنة الكل»** في **اليوم**. من **الإعدادات** يمكنك جدولة المزامنة (15/30/60 دقيقة) وتغيير السمة والتبديل بين 12 لغة دون تغيير لغة السوار.

<p align="center">
  <img src="../images/today-en.png" width="560" alt="شاشة اليوم في الوضع الداكن مع إجماليات النشاط والجدول الزمني للنوم">
  <br><em>شاشة اليوم في الوضع الداكن مع الجدول الزمني للنوم والإجماليات (بيانات تجريبية).</em>
</p>

## الاستخدام اليومي

- **القياسات المباشرة:** اختر **معدل ضربات القلب** أو **التوتر** في **اليوم** (ابقَ ساكناً نحو 40 ثانية للتوتر).
- **النوم والاتجاهات:** مرّر المؤشر فوق **مراحل النوم** أو استخدم الأسهم، وقارن الأيام في **الصحة ← إجمالي النوم** وانسخ الملخص إلى الحافظة.
- **التمارين:** افتح **التمارين** لعرض منحنيات النبض وSpO₂ ومناطق النبض ووقت التعافي.
- **التخصيص:** أدر المنبهات وهدف الخطوات وطقس [Open-Meteo](https://open-meteo.com/) (أطوار القمر والمد والجزر) وواجهات `.hwt` المتوافقة (194 × 368) ولوحة سطح المكتب (شريط النظام / شريط Omarchy) والإشعارات وتحكم الموسيقى MPRIS و**العثور على السوار / الهاتف**.

## البيانات والنسخ الاحتياطي

- الأرشيف المحلي SQLite (`~/.local/share/huawei-band-linux/health.sqlite`) وملفات CSV/JSON غير مشفّرة ومقتصرة على حساب المستخدم الخاص بك.
- يمكنك استيراد **Apple Health XML** من **الأرشيف ← استيراد Apple Health XML**.
- لنقل البيانات أو قبل إعادة الضبط، أنشئ نسخة مشفّرة `.bandvault` من **الأرشيف** أو **السوار ← نسخ السوار احتياطياً**.

## البناء من الشيفرة المصدرية

يتطلب Rust 1.99.1 ([mise.toml](../../mise.toml)) ومصرّف C و`pkg-config` وGTK 4.10+ وlibadwaita 1.5+ وOpenSSL وBlueZ وD-Bus و`secret-tool` و`curl`.

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

لحزمة Arch: `cd packaging && makepkg -si`. وعلى Debian/Ubuntu ثبّت `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`.

[دليل iPhone](../../ios/i18n/README.ar.md) · [دليل Android](../../android/i18n/README.ar.md) · [الخصوصية والأمان](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [الشكر والتقدير](../../NOTICE)

</div>
