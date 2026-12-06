# نسخة التوزيع: مجلد + zip فيه كل اللي بيلزم المحرر وقت التشغيل. بيبني بـbuild.ps1 -NoCopy (ما بيلمس مجلد nahj ولا بينشر إشي).
# الاستعمال:  powershell -ExecutionPolicy Bypass -File editor\dist.ps1 [-SkipBuild] [-Installer] [-Out build/dist-test]
#   -SkipBuild  جمّع من ملفات موجودة بـ CARGO_TARGET_DIR\release بدون بناء
#   -Installer  كمان اطلع مثبّت بخطوة وحدة nahj-<إصدار>-setup.exe (إطلاق\مثبّت\ابنِ_المثبّت.ps1)
param([switch]$SkipBuild, [switch]$Installer, [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'dist-test'))
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$editor = $PSScriptRoot
$repo   = Split-Path -Parent $editor
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'dist-target') }
$release = Join-Path $env:CARGO_TARGET_DIR 'release'
if ($env:NAHJ_PRIVATE_LESSONS -eq '1') { throw 'التوزيع يتطلب بناء الواجهة العامة' }
foreach ($asset in 'show.js', 'show', 'show.css') {
    if ($SkipBuild -and (Test-Path -LiteralPath (Join-Path $editor "dist\$asset"))) {
        throw 'البناء الحالي يضم الجولة الداخلية. أعد بناء المحرر للتوزيع'
    }
}

# مسارات سجل cargo وأدوات rustup (وفيها اسم مستخدم ويندوز) بتنكتب برسائل الانهيار داخل الملفات الثنائية: بنبدّلها قبل التوزيع.
# متغيّر الهدف بينضاف على أعلام lang0/.cargo/config.toml (crt-static) وما بيمحيها، بعكس RUSTFLAGS.
$cargoHome  = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
if ("$cargoHome$rustupHome" -match '\s') {
    Write-Host 'تنبيه: مسار cargo/rustup فيه فراغ، ما قدرت أبدّل المسارات داخل الملفات الثنائية' -ForegroundColor Yellow
} else {
    $remap = "--remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$rustupHome=rustup"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $remap
    $env:CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS = $remap
}

if (-not $SkipBuild) {
    & (Join-Path $editor 'build.ps1') -NoCopy
}
$builtEditor = Join-Path $release 'midad.exe'
$stamp = $builtEditor + '.profile'
$expected = 'public ' + (Get-FileHash -LiteralPath $builtEditor -Algorithm SHA256).Hash
if (-not (Test-Path -LiteralPath $stamp) -or [IO.File]::ReadAllText($stamp) -ne $expected) {
    throw 'أعد بناء مِداد بالواجهة العامة قبل إنشاء الحزمة'
}

$version = (Get-Content (Join-Path $editor 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
$name = "نهج-$version"
$dir  = Join-Path $Out $name
$zip  = Join-Path $Out "nahj-$version.zip"
if ($Out -like "$env:USERPROFILE\nahj*") { throw 'مجلد التوزيع ما بيكون مجلد nahj الحقيقي' }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath $zip)) { throw 'اختر مجلد إخراج فارغًا لتجهيز حزمة جديدة' }

# 1-2) البرامج والحزم والرخصة والإشعارات (نفس اللي بينسخه build.ps1 لمجلد nahj)
. (Join-Path $editor 'dist-files.ps1')
Copy-NahjFiles $repo $release $dir 'مِداد.exe'
Copy-NahjZ3 $repo $dir -Required
foreach ($lic in 'LICENSE-MIT', 'LICENSE-APACHE') {
    Rename-Item -LiteralPath (Join-Path $dir "$lic.txt") -NewName $lic
}

# 3) الأمثلة والمرجع من المصدر العام، بلا مواد الدروس.
& python -X utf8 (Join-Path $repo 'scripts\stage-public-docs.py') $dir
if ($LASTEXITCODE -ne 0) { throw 'تعذّر تجهيز الأمثلة والمرجع' }
$engineDir = Join-Path $dir 'محرك'
New-Item -ItemType Directory -Path $engineDir | Out-Null
foreach ($item in 'lang0.exe', 'python', 'z3') {
    $from = [IO.Path]::GetFullPath((Join-Path $dir $item))
    if ([IO.Path]::GetDirectoryName($from) -ne [IO.Path]::GetFullPath($dir)) { throw "مسار غير متوقع: $from" }
    Move-Item -LiteralPath $from -Destination $engineDir
}
Copy-Item -LiteralPath (Join-Path $engineDir 'lang0.exe') -Destination (Join-Path $engineDir 'nahj.exe')
Copy-Item -LiteralPath (Join-Path $repo 'نهج-بنهج\بذرة_x64\نهج_x64.exe') -Destination (Join-Path $engineDir 'nahj-x64.exe')
# يبحث المحركان عن الحزم بجانب مسار الأداة. تُنسخ من نفس الحزم المعروضة للمستخدم.
Copy-Item -LiteralPath (Join-Path $dir 'حزم') -Destination $engineDir -Recurse
Copy-Item -LiteralPath (Join-Path $repo 'إطلاق\حزمة\ابدأ-هنا.md') -Destination $dir
Copy-Item -LiteralPath (Join-Path $repo 'سياسة-الاسم-والشعار.md') -Destination $dir
if (-not $env:NAHJ_STARTER_GUIDE -or -not (Test-Path -LiteralPath $env:NAHJ_STARTER_GUIDE -PathType Leaf)) {
    throw 'حدّد دليل البداية العام بصيغة PDF عبر NAHJ_STARTER_GUIDE'
}
Copy-Item -LiteralPath $env:NAHJ_STARTER_GUIDE -Destination (Join-Path $dir 'دليل-البداية.pdf')
& python (Join-Path $repo 'scripts\notices.py') --check *> $null
if ($LASTEXITCODE -ne 0) { throw 'إشعارات التبعيات لا تطابق هذا البناء' }

# 5) zip بأسماء UTF-8 وفواصل «/» (ضغط PowerShell 5.1 ممكن يكتب «\»)
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$stream = [IO.File]::Open($zip, [IO.FileMode]::CreateNew)
$archive = New-Object IO.Compression.ZipArchive($stream, [IO.Compression.ZipArchiveMode]::Create, $false, [Text.Encoding]::UTF8)
try {
    foreach ($f in Get-ChildItem -LiteralPath $dir -Recurse -File) {
        $entry = $name + '/' + $f.FullName.Substring($dir.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, $entry, [IO.Compression.CompressionLevel]::Optimal)
    }
} finally { $archive.Dispose(); $stream.Dispose() }

$files = Get-ChildItem -LiteralPath $dir -Recurse -File
Write-Host ("`nالمجلد: {0}  ({1} ملف، {2:N2} MB)" -f $dir, $files.Count, (($files | Measure-Object Length -Sum).Sum / 1MB))
$files | Sort-Object Length -Descending | Select-Object -First 8 | ForEach-Object { Write-Host ("  {0,9:N0} KB  {1}" -f ($_.Length / 1KB), $_.FullName.Substring($dir.Length + 1)) }
Write-Host ("zip: {0}  {1:N2} MB  sha256 {2}" -f $zip, ((Get-Item $zip).Length / 1MB), (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower())

if ($Installer) {
    & (Join-Path $repo 'إطلاق\مثبّت\ابنِ_المثبّت.ps1') -Source $dir -Out $Out -Version $version
}
