# مثبّت نهج بخطوة وحدة: بياخد مجلد توزيع (من editor\dist.ps1) وبيطلع ملف واحد nahj-<إصدار>-setup.exe.
# بيترجم Setup.cs بـcsc تبع .NET Framework 4 (موجود بكل ويندوز 10/11): ما في أدوات للتنزيل.
# الاستعمال:
#   powershell -ExecutionPolicy Bypass -File إطلاق\مثبّت\ابنِ_المثبّت.ps1 -Source build\dist-test\nahj-0.1.1 [-Out build\installer] [-WebView2 MicrosoftEdgeWebView2RuntimeInstallerX64.exe]
#   -WebView2: مثبّت WebView2 الكامل (Evergreen Standalone x64، من مايكروسوفت، بلا تعديل) بيتضمّن بالمثبّت كمورد ويشتغل بس إذا المكوّن مش مثبّت. بلاه، المثبّت بيرجع للتنزيل.
param([Parameter(Mandatory = $true)][string]$Source, [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'installer'), [string]$Version, [string]$WebView2)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$here = $PSScriptRoot
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) { throw "ما لقيت csc.exe: $csc" }
$Source = (Resolve-Path -LiteralPath $Source).Path

# المحرر: midad.exe (النسخ القديمة كان اسمها noon-editor.exe)
$editorExe = @('مِداد.exe', 'midad.exe', 'noon-editor.exe') | Where-Object { Test-Path (Join-Path $Source $_) } | Select-Object -First 1
if (-not $editorExe) { throw "ما في midad.exe بـ $Source" }
$engine = if (Test-Path -LiteralPath (Join-Path $Source 'محرك\lang0.exe')) { 'محرك\lang0.exe' } else { 'lang0.exe' }
if (-not (Test-Path -LiteralPath (Join-Path $Source $engine))) { throw "محرك نهج غير موجود في $Source" }
if (-not $Version) {
    $leaf = Split-Path -Leaf $Source
    $Version = if ($leaf -match '(\d+\.\d+\.\d+)') { $Matches[1] } else { '0.0.0' }
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$stage = Join-Path $Out 'stage'
if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
Copy-Item -LiteralPath $Source -Destination $stage -Recurse
if ($editorExe -eq 'noon-editor.exe') { Rename-Item -LiteralPath (Join-Path $stage $editorExe) 'midad.exe' }
# الأمر اللي بيكتبه المستخدم بالطرفية: nahj (نسخة من lang0.exe؛ المحرر بيضل يدوّر على lang0.exe جنبه)
$cli = Join-Path (Split-Path -Parent (Join-Path $stage $engine)) 'nahj.exe'
if (-not (Test-Path -LiteralPath $cli)) { Copy-Item -LiteralPath (Join-Path $stage $engine) -Destination $cli }
[IO.File]::WriteAllText((Join-Path $stage 'VERSION.txt'), $Version)

# مورد الإصدار (تبويب التفاصيل، وSmartScreen، وSignPath): اسم منتج واحد لكل ملفات الإصدار («نهج (nahj)» من config.rs) والإصدار من -Version بأربع خانات
$config = [IO.File]::ReadAllText((Join-Path $here '..\..\lang0\src\config.rs'), [Text.Encoding]::UTF8)
function Get-ConfigName([string]$Const) {
    if ($config -notmatch ('pub const ' + $Const + ': &str = "([^"]*)";')) { throw "$Const مش موجود بـlang0\src\config.rs" }
    return $Matches[1]
}
$productName = (Get-ConfigName 'LANG_NAME_AR') + ' (' + (Get-ConfigName 'LANG_BRAND_LATIN') + ')'
$fileVersion = if ($Version -match '^\d+\.\d+\.\d+$') { "$Version.0" } else { $Version }
function New-AssemblyInfo([string]$Title) {
    $path = Join-Path $Out ('AssemblyInfo-' + ($Title -replace '\W', '') + '.cs')
    $text = @(
        'using System.Reflection;',
        "[assembly: AssemblyTitle(`"$Title`")]",
        "[assembly: AssemblyProduct(`"$productName`")]",
        "[assembly: AssemblyVersion(`"$fileVersion`")]",
        "[assembly: AssemblyFileVersion(`"$fileVersion`")]",
        "[assembly: AssemblyInformationalVersion(`"$Version`")]"
    ) -join "`r`n"
    [IO.File]::WriteAllText($path, $text + "`r`n", (New-Object Text.UTF8Encoding($true)))
    return $path
}
$infoSetup = New-AssemblyInfo 'Nahj Setup'
$infoUninstall = New-AssemblyInfo 'Nahj Uninstall'
$src = @((Join-Path $here 'Setup.cs'), (Join-Path $here 'WebView2Prerequisite.cs'))
$refs = '/r:System.dll', '/r:System.Core.dll', '/r:System.Windows.Forms.dll', '/r:System.IO.Compression.dll', '/r:System.IO.Compression.FileSystem.dll'
$common = @('/nologo', '/codepage:65001', '/optimize+', '/target:winexe', '/platform:anycpu') + $refs

# 1) المزيل (بلا حزمة) جوّا الحزمة
& $csc @common '/define:UNINSTALLER' "/out:$(Join-Path $stage 'uninstall.exe')" $src $infoUninstall
if ($LASTEXITCODE -ne 0) { throw 'فشلت ترجمة المزيل' }

# 2) الحزمة zip بأسماء UTF-8 (بلا مجلد علوي)
$payload = Join-Path $Out 'payload.zip'
if (Test-Path $payload) { Remove-Item -LiteralPath $payload -Force }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$stream = [IO.File]::Open($payload, [IO.FileMode]::CreateNew)
$archive = New-Object IO.Compression.ZipArchive($stream, [IO.Compression.ZipArchiveMode]::Create, $false, [Text.Encoding]::UTF8)
try {
    foreach ($f in Get-ChildItem -LiteralPath $stage -Recurse -File) {
        $entry = $f.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, $entry, [IO.Compression.CompressionLevel]::Optimal)
    }
} finally { $archive.Dispose(); $stream.Dispose() }

# 3) المثبّت (الحزمة مورد مضمّن)
$res = @("/resource:$payload,payload.zip")
if ($WebView2) {
    if (-not (Test-Path -LiteralPath $WebView2 -PathType Leaf)) { throw "ما لقيت مثبّت WebView2: $WebView2" }
    $sig = Get-AuthenticodeSignature -LiteralPath $WebView2
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation') { throw "توقيع مثبّت WebView2 مش صالح من مايكروسوفت: $($sig.Status)" }
    $res += "/resource:$((Resolve-Path -LiteralPath $WebView2).Path),webview2.exe"
}
$setup = Join-Path $Out "nahj-$Version-setup.exe"
& $csc @common @res "/win32icon:$(Join-Path $here '..\..\editor\src-tauri\icons\icon.ico')" "/out:$setup" $src $infoSetup 2>$null
if ($LASTEXITCODE -ne 0) {
    # بلا أيقونة إذا ما في ملف أيقونة
    & $csc @common @res "/out:$setup" $src $infoSetup
    if ($LASTEXITCODE -ne 0) { throw 'فشلت ترجمة المثبّت' }
}
Remove-Item -LiteralPath $stage -Recurse -Force
Remove-Item -LiteralPath $payload -Force
Remove-Item -LiteralPath $infoSetup, $infoUninstall -Force
$mb = [math]::Round((Get-Item $setup).Length / 1MB, 1)
Write-Host "المثبّت: $setup ($mb MB)"
