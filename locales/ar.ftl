# LangowanServer UI strings — العربية (ar).
# ترجمة أعدّتها الآلة (مراجعة ناطقي اللغة معلّقة، tech_debt #9).
# رسالة واحدة في كل سطر؛ يجب أن تطابق المفاتيح en.ftl (يُتحقق منها بالاختبارات
# الوحدوية وبـ CI).

app-title = LangowanServer
win-title = LangowanServer — لوحة التحكم

tab-dashboard = لوحة التحكم
tab-config = الإعدادات
tab-install = التثبيت
tab-plugins = الإضافات
tab-about = حول
tabs-disabled-tooltip = هذا القسم مخطط له لكنه غير منفَّذ بعد — راجع docs/tech_debt.md في المستودع.
tabs-disabled-label = (مخطط له)

demo-banner = وضع العرض التوضيحي — الواجهة الخلفية لسطح المكتب غير متصلة. الخدمات المعروضة أدناه للتوضيح فقط.

dash-stack-line = Stack: {$name}
dash-no-stack-title = لا يوجد Stack مُهيَّأ
dash-no-stack-hint = لم يعثر LangowanServer على ملف Stack. أنشئ ملف langowanserver.toml (انظر examples/ في المستودع) أو وجّه متغير البيئة LANGOWANSERVER_STACK إليه. لوحة التثبيت الرسومية مخططة لمرحلة لاحقة — راجع docs/tech_debt.md.
dash-services-title = الخدمات

card-state-label = الحالة
card-pid-label = PID
card-ports-label = المنافذ
card-no-control-hint = هذه الخدمة معطّلة أو لا يوجد لها تعريف عملية في ملف Stack، لذا لا يمكن التحكم بها من هنا.

port-free = حر
port-in-use = قيد الاستخدام

state-stopped = متوقفة
state-starting = قيد البدء
state-running = قيد التشغيل
state-stopping = قيد التوقف
state-crashed = انهارت
state-unknown = غير معروفة
state-disabled = معطّلة

kind-web-server = خادم ويب
kind-database = قاعدة بيانات
kind-php-runtime = بيئة PHP
kind-cache = ذاكرة مؤقتة
kind-quick-app = تطبيق سريع
kind-tool = أداة
kind-other = أخرى

proto-tcp = TCP
proto-udp = UDP

btn-start = تشغيل
btn-stop = إيقاف
btn-restart = إعادة تشغيل

msg-action-failed = فشل الإجراء: {$reason}
msg-already-running = {$id} قيد التشغيل بالفعل.
msg-not-running = {$id} ليس قيد التشغيل.
msg-no-process = لا يوجد تعريف عملية للخدمة {$id} في ملف Stack.
msg-started = بدأ تشغيل {$id} (PID {$pid}).
msg-stopped = تم إيقاف {$id}.
msg-restarted = تمت إعادة تشغيل {$id}.
msg-stack-error = تعذّر تحميل ملف Stack: {$reason}
msg-unsupported-action = إجراء غير معروف: {$action}
msg-no-service = لا توجد خدمة {$id} في ملف Stack.

locale-label = اللغة
locale-name-en = English
locale-name-id = Bahasa Indonesia
locale-name-es = Español
locale-name-fr = Français
locale-name-de = Deutsch
locale-name-pt-br = Português (Brasil)
locale-name-zh-cn = 简体中文
locale-name-ru = Русский
locale-name-ja = 日本語
locale-name-ko = 한국어
locale-name-ar = العربية
locale-name-hi = हिन्दी

footer-version = LangowanServer {$version}

about-title = حول
about-about-heading = حول هذا المشروع
about-license-heading = الترخيص
about-donate-heading = دعم المشروع
about-back = العودة إلى لوحة التحكم

tray-show = إظهار LangowanServer
tray-quit = إنهاء

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = نشاط الخدمات
events-empty = لم تُسجَّل أي إجراءات للخدمات بعد.
card-deferred-hint = التحكم في خدمة {$runtime} مخطط له في الإنجاز M5 — راجع docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} يستخدم بيئة التشغيل {$runtime} التي يُخطط للتحكم في خدمتها في الإنجاز M5 (tech_debt #21).
msg-not-installed = {$id} غير مثبت كخدمة نظام تشغيل بعد — شغّل أمر واجهة السطر: langowanserver service install {$id}.
