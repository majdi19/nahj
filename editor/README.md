# مِداد

محرر عربي أولًا: CodeMirror 6 + غلاف Tauri 2 لويندوز. المحرك:
- **تطبيق سطح المكتب**: المفسّر الأصلي `lang0.exe` (مبني بميزة `tools` وبلا بايثون: ما بيستورد `python*.dll` ويشتغل على جهاز ما فيه بايثون) بجانب `midad.exe`. جسر بايثون مكوّن اختياري `lang0-python.exe` (ميزتا `python,tools`) بنفس المجلد: `lang0.exe` بيسلّمه البرنامج لما يستعمل الجسر، وبغيابه أو غياب بايثون بيعطي رسالة X023 عربية واضحة. الامتداد `.nahj` (والقديم `.l0` بينفتح). أوامر Rust (`src-tauri/src/live.rs`: `run_start` و`run_answer` و`run_eval` و`run_stop`) تشغّل `lang0 --live --repl ملف.nahj` بأنابيب: stdout يُبَثّ للواجهة قطعةً قطعة (أحداث `nahj-run`)، و«اسأل» تنتظر جوابك فعلًا (علامة U+E002 بعد نص السؤال، والجواب سطر على stdin)، وتقرير النهاية سطر JSON بعد U+E005، وبعده تبقى العملية جلسة «نهج›» (طلب السطر = U+E006 + المصدر). المهلة 10 ثوانٍ تُحسب على زمن الحساب فقط (متوقفة وقت الانتظار على جواب)، وسقف الناتج 4 ميغا، و«إيقاف»/Ctrl+C يقتل شجرة العملية. البروتوكول موثّق بـ`lang0/src/repl_cli.rs`.
- **المتصفح**: مفسّر WASM داخل عامل ويب (`src/worker.js`). «اسأل» بإعادة التشغيل: التشغيل يقف بحالة آلية (`needsInput`)، الواجهة تضع المؤشر، وعند الجواب يُعاد التشغيل بكل الأجوبة وتُرسم الزيادة فقط (بذرة عشوائية ثابتة). جلسة «نهج›» داخل العامل (`session_run` و`repl_eval`). «إيقاف» أو مهلة 10 ثوانٍ يُنهيان العامل (الناتج الجزئي لا يُحفظ بالمتصفح لأن التشغيل دفعة واحدة).
- الكونسول (`src/console.js`): ورقة الناتج هي الطرفية: تشغيلات متراكمة تحت فاصل، المؤشر داخل سطر السؤال، ↑/↓ تاريخ (200)، Ctrl+C نسخ أو إيقاف، Ctrl+L مسح الورقة، وبآخرها سطر «نهج›».

```
powershell -ExecutionPolicy Bypass -File editor\build.ps1   # يبني الكل وينسخ لـ %USERPROFILE%\nahj (يغلق المحرر المفتوح)
powershell -ExecutionPolicy Bypass -File editor\build.ps1 -NoCopy -SkipRust   # الواجهة وTauri فقط، بدون نسخ

npm install ; npm run build ; npm run serve   # نسخة الويب على http://127.0.0.1:5183
node scripts/verify.mjs    # فحص كروم headless: الأمثلة، الأخطاء، الفاصلة، المائل، الإيقاف
node scripts/console-e2e.mjs ../spikes/console-shots          # معايير الكونسول (design-brief-console.md)
node scripts/hover-division-e2e.mjs ../spikes/console-shots   # عزل العمليات والقسمة المعكوسة والبطاقات (design-brief-hover-division.md)
node scripts/e2e.mjs       # الفحص الشامل
python scripts/gen-slash-font.py   # يولّد خط القسمة المعكوسة src/fonts/noon-slash-*.woff
node scripts/shots.mjs     # لقطات وقياسات (900/1174/1600 × فاتح/داكن) إلى ../spikes/editor2-shots
node scripts/contrast.mjs  # نسب التباين
```

بعد تعديل محلل اللغة: ابنِ wasm (أو `build.ps1`) ثم `npm run build`.

## المنقّح («خطوة خطوة») ودعم المحررات
- **المنقّح بيشتغل على المحرك (المفسّر بـWASM جوّا المحرر)، مش على مترجم x64.** برنامج مترجم لـexe ما إله نقاط توقف ولا تتبّع خطوة خطوة؛ للتتبّع شغّل البرنامج بالمحرر. إذا اختلف سلوك exe عن المحرك فالمنقّح ما رح يبيّن الفرق.
- **إضافة VS Code** (`editors/vscode/`) مع خادم `lang0-lsp`: تلوين، أخطاء، تلميح، إكمال، و«روح للتعريف» (دوال، متغيّرات، ثوابت، أنواع، معاملات، وملف مستورد بـ«استخدم» من نفس المجلد). ما في إعادة تسمية.
- بعد تعديل `lang0/كلمات.txt` التلوين والإزاحة بيتولّدوا منه: `node editors/vscode/scripts/gen-grammar.js` (و`python scripts/كلمات.py طبّق` بيشغّله)، وبعدين ابنِ الخادم.

## الملفات
- `src/main.js` الواجهة، `src/lang-mode.js` التلوين (هادئ «أ» + أوضح «ب» مع تلوين دلالي) والاتجاه الثنائي والبحث،
  `src/semantic-live.js` التلوين الدلالي للأسطر المتغيّرة والظاهرة بس، `src/lint-bg.js` + `src/check-worker.js` فحص الملف الكبير بعامل،
  `src/engine.js` المحرّك (Tauri أو WASM)، `src-tauri/src/lib.rs` أمر التشغيل.
- الخطوط محلية من `@fontsource` (IBM Plex Sans Arabic، Cascadia Code للاتيني فقط، Noto Naskh/Kufi كبدائل) تُنسخ إلى `dist/fonts`.
- الإعدادات المحفوظة (localStorage): `nahj.theme` و`nahj.font` و`nahj.colours` و`nahj.draft`.
