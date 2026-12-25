<div dir="rtl">

# Open Band 10 لـ iPhone

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **العربية**

[تحميل لنظام iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

يتصل Open Band 10 مباشرة بسوار Huawei Band 10 عبر البلوتوث، مما يتيح لك مزامنة سجلك ومراجعته بعيداً عن الحاسوب. تتطلب توقعات الطقس اتصالاً بالإنترنت.

## التثبيت والاتصال

1. حمّل ملف IPA غير الموقّع و`SHA256SUMS` من الإصدار نفسه، وتحقق منه قبل التوقيع على Linux عبر `sha256sum -c --ignore-missing SHA256SUMS`. **وقّع ملف IPA لجهاز iPhone قبل التثبيت.** يمكنك أيضاً فتح `BandRoute.xcodeproj` في Xcode واختيار فريقك ومعرّف حزمة فريد ضمن **Signing & Capabilities** ثم التشغيل على جهازك.
2. زامن أي سجل غير محفوظ على الجهاز السابق وافصله. قد يستبدل الإقران الجديد الاتصال السابق. إذا كان السوار يعمل بالفعل مع هذا الـ iPhone، أعد الاتصال دون إعادة ضبط.
3. اضغط بطاقة الجهاز في **اليوم**، واسمح بالبلوتوث، واختر **البحث عن Band 10** ثم حدد سوارك. عند الإقران الجديد أدخل ملفك الشخصي وأكّد على المعصم.
4. تبدأ المزامنة عند الاتصال، واسحب للأسفل للتحديث. إذا لم يُؤكَّد ملفك الشخصي أعد المحاولة من **السوار ← الملف الشخصي والأهداف**.

## الاستخدام اليومي

- **اليوم والصحة** — اضغط أيقونة القلب أو التوتر للقياس، وافتح البطاقة لاستعراض السجل ومراحل النوم والاتجاهات الأسبوعية.
- **التمارين** — اسمح بالموقع الدقيق للمسارات الخارجية. يبدأ التسجيل عندما يطلب السوار GPS ويتوقف عند الانتهاء أو الانفصال.
- **السوار** — أدر المنبهات وواجهات الساعة المتوافقة والتنبيهات والطقس. اختر مدينة ثابتة لتجنب الوصول للموقع. يستخدم الطقس التلقائي أسماء مواقع Apple وتوقعات Open-Meteo؛ تقديرات المد والجزر غير صالحة للملاحة.
- **الموسيقى والإشعارات** — اسمح بالوصول للوسائط من أجل Apple Music، وفعّل مشاركة إشعارات iOS فقط إذا أردت ظهور الرسائل على السوار.
- **الأرشيف** — استورد أو صدّر ملفات JSON وCSV حتى 128 ميبيبايت مع خيار الحماية بكلمة مرور (لا تشمل الصادرات مسارات GPS ومفاتيح الإقران).

## الاتصال بـ Linux عبر Wi-Fi

أبقِ السوار متصلاً بـ iPhone واتبع [خطوات Wi-Fi](../../docs/i18n/README.ar.md) على شبكة موثوقة مع إبقاء رمز QR خاصاً. ما دام التطبيق مفتوحاً على الهاتف، يمكن للحاسوب طلب القياسات والمزامنة وإرسال الطقس وتعديل الإعدادات المدعومة.

تُكمل المزامنة فجوات آخر 30 يوماً وتحدّث اليوم الحالي، وتُعطى الأولوية للبيانات المحلية وتُنسخ المسارات المحفوظة تلقائياً إلى Linux. لإلغاء الوصول اختر **نسيان الحاسوب** على iPhone و**نسيان iPhone** على Linux.

## التطوير

من جذر المستودع شغّل `./ios/tests/run.sh` لاختبارات البلوتوث والبروتوكول المحاكاة. مع Swift وDarwin Swift SDK على Linux، يُنتج `./ios/build-linux.sh` ملف IPA غير موقّع ضمن `target/` (إصدارات GitHub تُبنى بـ Xcode).

توفر خدمة الشبكة المنزلية الاختيارية (`ios/share.sh`) أحدث بناء على `/OpenBand10.ipa` عبر HTTP على المنفذ 53317 (للاستخدام في شبكة منزلية موثوقة فقط؛ التوقيع مطلوب).

[خريطة البروتوكول](../mapping/README.md) · [بروتوكول الطقس](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [الشكر والتقدير](../../NOTICE)

</div>
