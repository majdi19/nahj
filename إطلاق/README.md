<div dir="rtl">

# بناء نهج ومِداد 0.1.0 من المصدر

إذا أردت تجربة اللغة، نزّل [إصدار ويندوز](../../../releases/tag/v0.1.0) واتبع [دليل البداية](../دليل/دليل-البداية.pdf).

## محرك نهج

ثبّت [Rust](https://rustup.rs/) وافتح PowerShell في جذر المستودع. ابنِ المحرك مع أدواته، ثم شغّل مثال البداية.

</div>

```powershell
Push-Location lang0
cargo build --locked --release --features tools
Pop-Location
& .\lang0\target\release\lang0.exe .\أمثلة\بداية\01-مرحبا.nahj
```

<div dir="rtl">

تجد في [مرجع اللغة](../lang0/docs/ref/) استعمالات المحرك، وفي [نهج-بنهج](../نهج-بنهج/) مصدر مترجم x64 وملفات الإقلاع.

## محرّر مِداد

يتطلب بناء مِداد على ويندوز Rust وNode.js وPython وهدف Rust للمتصفح. ابنِ المحرر من الجذر بالأوامر الآتية.

</div>

```powershell
rustup target add wasm32-unknown-unknown
powershell -ExecutionPolicy Bypass -File editor\build.ps1 -NoCopy
```

<div dir="rtl">

## تشغيل الاختبارات

شغّل Cargo من داخل مجلد `lang0` ليقرأ إعداد الربط المرفق. تحتاج اختبارات القبول إلى Python، ويمكن تشغيل اختبارات البرهان باستخدام `NAHJ_Z3` للإشارة إلى مسار `z3.exe`.

</div>

```powershell
Push-Location lang0
cargo test --locked --features tools
Pop-Location
```

<div dir="rtl">

[شروط الرخصة](../README.md#التوثيق-والرخصة) · [إشعارات المكتبات الخارجية](../THIRD-PARTY-NOTICES.txt)

</div>
