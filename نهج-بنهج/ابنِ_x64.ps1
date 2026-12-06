# بيبني مترجم x64 من البذرة بلا بايثون ولا Rust، وبيتأكد إنه ثابت (المترجم بيطلّع حاله بايت بايت).
#   powershell -NoProfile -ExecutionPolicy Bypass -File ابنِ_x64.ps1 [-Out مجلد] [-UpdateSeed]
#   البذرة -> تجميع المصدر -> مترجم1 -> (مترجم1 بيجمّع وبيترجم) -> مترجم2، ولازم مترجم1 == مترجم2.
#   إذا المصادر تغيّرت عن البذرة فمترجم1 و2 ممكن يختلفوا بشكل سليم، ساعتها لازم مترجم2 == مترجم3.
# أسماء المصادر وترتيبها وتعديلات المحلّل بتنقرا وقت التجميع من «قائمة_التجميع_x64.txt»، فتغيير القائمة بده بس -UpdateSeed.
# ترجمة برنامج: نهج_x64.exe المصدر.nahj الناتج.exe
# لسا بده بايثون/Rust: الفحوص («فحص_*.py»)، وعمل بذرة من الصفر («إقلاع_x64.py --بذرة») إذا تغيّرت المصادر بشكل ما بتقدر
# البذرة الحالية تترجمه (ميزة لغة جديدة جوّا المترجم نفسه، أو دالة «خام_مترجم_*» جديدة مستعملة بالمدخل).
param([string]$Out = (Join-Path $env:TEMP 'nahj-x64'), [switch]$UpdateSeed)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false

$here = $PSScriptRoot
$seed = Join-Path $here 'بذرة_x64\نهج_x64.exe'
if (-not (Test-Path -LiteralPath $seed)) { Write-Host "البذرة مش موجودة: $seed"; exit 1 }
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
New-Item -ItemType Directory -Force -Path $Out | Out-Null

function Sha($path) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower() }

# مرحلة: المترجم «$compiler» بيجمّع المصدر من هالمجلد وبيترجمه
function Build-Stage($compiler, $number) {
    $source = Join-Path $Out "مصدر$number.noon"   # ملف مؤقت: البذرة الأقدم من تغيير الاسم بتقبل «.noon» بس، والجديدة الاثنين
    $exe = Join-Path $Out "مترجم$number.exe"
    Remove-Item -LiteralPath $source, $exe -Force -ErrorAction SilentlyContinue
    & $compiler '--اجمع' $here $source
    if ($LASTEXITCODE -ne 0) { Write-Host "فشل التجميع بالمرحلة $number (رمز $LASTEXITCODE)"; exit 1 }
    & $compiler $source $exe
    if ($LASTEXITCODE -ne 0) { Write-Host "فشلت الترجمة بالمرحلة $number (رمز $LASTEXITCODE)"; exit 1 }
    $hash = Sha $exe
    Write-Host ("مترجم{0}.exe  {1} بايت  sha256 {2}" -f $number, (Get-Item -LiteralPath $exe).Length, $hash)
    return $exe
}

# كلمات اللغة من «lang0\كلمات.txt» (إذا انتغيّر الجدول بينكتب «كلمات_x64.nahj» من جديد وبيتجمّع مع المصدر)
if (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $here) 'lang0\كلمات.txt')) {
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $here 'ولّد_كلمات_x64.ps1')
    if ($LASTEXITCODE -ne 0) { Write-Host 'فشل توليد كلمات x64'; exit 1 }
}

Write-Host ("البذرة        sha256 " + (Sha $seed))
$one = Build-Stage $seed 1
$two = Build-Stage $one 2
$last = $two
if ((Sha $one) -ne (Sha $two)) {
    Write-Host 'مترجم1 غير مترجم2 (المصادر غير اللي انبنت منها البذرة)، منبني مرحلة تالتة'
    $last = Build-Stage $two 3
    if ((Sha $two) -ne (Sha $last)) { Write-Host 'فشل: ما وصلنا نقطة ثابتة'; exit 1 }
}
$final = Join-Path $Out 'نهج_x64.exe'
Copy-Item -LiteralPath $last -Destination $final -Force
Write-Host "نجح: نقطة ثابتة بايت بايت. المترجم: $final"
if ((Sha $final) -eq (Sha $seed)) {
    Write-Host 'البذرة مطابقة للمصادر.'
} elseif ($UpdateSeed) {
    Copy-Item -LiteralPath $final -Destination $seed -Force
    Write-Host 'تحدّثت البذرة (لازم تنعمل كومت).'
} else {
    Write-Host 'البذرة أقدم من المصادر (التحديث بـ -UpdateSeed).'
}
exit 0
