<div dir="rtl">

# نهج

نهج لغة برمجة كلماتها عربية، ومعها محرّر اسمه «مِداد». يُقرأ البرنامج فيها كما تقول الفكرة بلسانك، وتأتي رسائل الخطأ بالعربية أيضًا.

[English](#english)

<p align="center">
  <img src=".github/midad.png" alt="محرّر مِداد وفيه برنامج فاتورة مكتبة بنهج وناتجه" width="820">
</p>

يمكنك تجربة اللغة مباشرة [من المتصفح](https://majdi19.github.io/nahj/) دون تنزيل شيء. وإن أردت النسخة المكتبية فهي في [صفحة أحدث إصدار](../../releases/latest) لويندوز. للبداية دليلان: [دليل البداية](دليل/دليل-البداية.pdf) و[دليل المكتبات](دليل/دليل-مكتبات-نهج.pdf).

## شكل البرنامج

```text
ليكن العلامة = 72
إذا العلامة لا تقل عن 60
    اطبع "ناجح"
```

```text
ناجح
```

ليس في البرنامج أقواس معقوفة ولا فواصل منقوطة. الإزاحة هي التي تحدّد الكتلة.

## حين تخطئ

لو كتبتَ «العلامه» بالهاء بدل التاء في السطر الثاني، يخبرك نهج بما حدث وبمكانه، ويقترح الصواب:

```text
خطأ [X001]: الاسم «العلامه» غير معرّف.
  ← درجات.nahj، السطر 2، العمود 5
  2 │ إذا العلامه لا تقل عن 60
  شرح: هل تقصد «العلامة»؟
  مثال: إذا العلامة لا تقل عن 60
```

وفي مِداد يظهر الخطأ في بطاقة مرتبة: الرسالة، ثم السطر، ثم زر «هل تقصد» الذي يصلح الاسم بنقرة، ثم طريقة الإصلاح:

<p align="center">
  <img src=".github/midad-error.png" alt="مِداد يعرض رسالة الخطأ بالعربية ويقترح الاسم «سعر_الدفتر»" width="820">
</p>

## ما في هذا الإصدار

مِداد محرّر تكتب فيه وتشغّل البرنامج بضغطة، ويعمل على ويندوز وفي المتصفح، ومعه أمثلة جاهزة تفتحها من زر «أمثلة»:

<p align="center">
  <img src=".github/midad-examples.png" alt="لوحة الأمثلة في مِداد بجانب برنامج الفاتورة" width="820">
</p>

وفي اللغة 17 حزمة للنصوص والجداول والترتيب والمجموعات والحساب والرسم، ولكل حزمة مثال. والرسم يسمح بفتح نافذة وتحريك شكل فيها في بضعة أسطر، كما في مثال الكرة:

<p align="center">
  <img src=".github/midad-ball.png" alt="مِداد يشغّل مثال الكرة المتحركة في نافذة رسم" width="820">
</p>

يشغّل البرامجَ محرّكٌ مكتوب بلغة Rust. ومترجم x64 المرفق مكتوب بنهج نفسها، وهو يحوّل البرامج التي يدعمها إلى ملفات `.exe`. وفي اللغة أيضًا أمر «تحقق» يتثبّت من شروط بعض الدوال، أو يعطيك مثالًا يكسرها.

أنصحك بأن تبدأ من [أمثلة البداية](أمثلة/بداية/). هي ستة برامج قصيرة، أولها «مرحبا» وآخرها الكرة المتحركة، وبينهما لعبة «احزر الرقم».

## التنزيل على ويندوز

من [صفحة أحدث إصدار](../../releases/latest) نزّل المثبّت `nahj-0.5.0-setup.exe`، أو النسخة المحمولة `nahj-0.5.0.zip` وافتح منها `مِداد.exe`. بعد التثبيت يفتح أي ملف `.nahj` في مِداد بنقرة مزدوجة.

المثبّت غير موقّع رقميًا بعد، فقد يعرض ويندوز تنبيه «ويندوز حمى جهازك». اضغط «مزيد من المعلومات» ثم «تشغيل على أي حال». وبصمات SHA-256 للملفات في `SHA256SUMS.txt` بصفحة الإصدار. وعلى الأجهزة التي فُعّل فيها التحكم الذكي بالتطبيقات (Smart App Control) يمنع ويندوز الملفات غير الموقّعة كليًا، فجرّب نهج من المتصفح على هذه الأجهزة.

## المساهمة

صياغة نهج مجمّدة منذ 0.5، فما تكتبه اليوم يبقى صحيحًا في الإصدارات القادمة. إن توقّف شيء أو خطرت لك فكرة، [افتح مسألة](../../issues) وأرفق السطر الذي جرّبته وما كنت تتوقعه. وأي مساعدة في أمثلة أوضح أو رسائل خطأ أدق أو توثيق أحسن مرحَّب بها.

## التوثيق والرخصة

[مرجع اللغة](lang0/docs/ref/) · [البناء من المصدر](إطلاق/README.md) · [إشعارات المكتبات الخارجية](THIRD-PARTY-NOTICES.txt)

الكود متاح برخصة MIT أو Apache-2.0، تختار منهما ما تشاء: [MIT](LICENSE-MIT) و[Apache-2.0](LICENSE-APACHE). أما استعمال اسمي «نهج» و«مِداد» وشعاريهما فتجد شروطه في [سياسة الاسم والشعار](سياسة-الاسم-والشعار.md).

نهج ومِداد من تطوير مجدي شادي خليل.

</div>

## English

**Nahj** is a programming language with Arabic keywords, together with an Arabic editor called **Midad**. Programs read the way you would say the idea aloud, and error messages are in Arabic. 0.5.0 is the current release, and its syntax is frozen: programs written today keep working in later versions.

- [Try it in your browser](https://majdi19.github.io/nahj/), no install needed.
- [Download the latest release for Windows x64](../../releases/latest): an installer or a portable ZIP (open `مِداد.exe`). The installer is unsigned, so Windows SmartScreen may show a warning.
- The interpreter is written in Rust. The x64 compiler is written in Nahj and produces Windows executables for the programs it supports.
- [Getting started](دليل/دليل-البداية.pdf) and the [library guide](دليل/دليل-مكتبات-نهج.pdf), both in Arabic, and [examples](أمثلة/بداية/).
- [Report an issue](../../issues) or [build from source](إطلاق/README.md). Licensed MIT OR Apache-2.0, at your option. See the [name and logo policy](سياسة-الاسم-والشعار.md).
