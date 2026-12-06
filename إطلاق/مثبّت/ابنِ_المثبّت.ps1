# مثبّت نهج بخطوة وحدة: بياخد مجلد توزيع (من editor\dist.ps1) وبيطلع ملف واحد nahj-<إصدار>-setup.exe.
# بيترجم Setup.cs بـcsc تبع .NET Framework 4 (موجود بكل ويندوز 10/11): ما في أدوات للتنزيل.
# الاستعمال:
#   powershell -ExecutionPolicy Bypass -File إطلاق\مثبّت\ابنِ_المثبّت.ps1 -Source build\dist-test\nahj-0.1.0 [-Out build\installer]
param([Parameter(Mandatory = $true)][string]$Source, [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'installer'), [string]$Version)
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

$src = @((Join-Path $here 'Setup.cs'), (Join-Path $here 'WebView2Prerequisite.cs'))
$refs = '/r:System.dll', '/r:System.Core.dll', '/r:System.Windows.Forms.dll', '/r:System.IO.Compression.dll', '/r:System.IO.Compression.FileSystem.dll'
$common = @('/nologo', '/codepage:65001', '/optimize+', '/target:winexe', '/platform:anycpu') + $refs

# 1) المزيل (بلا حزمة) جوّا الحزمة
& $csc @common '/define:UNINSTALLER' "/out:$(Join-Path $stage 'uninstall.exe')" $src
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
$setup = Join-Path $Out "nahj-$Version-setup.exe"
& $csc @common "/resource:$payload,payload.zip" "/win32icon:$(Join-Path $here '..\..\editor\src-tauri\icons\icon.ico')" "/out:$setup" $src 2>$null
if ($LASTEXITCODE -ne 0) {
    # بلا أيقونة إذا ما في ملف أيقونة
    & $csc @common "/resource:$payload,payload.zip" "/out:$setup" $src
    if ($LASTEXITCODE -ne 0) { throw 'فشلت ترجمة المثبّت' }
}
Remove-Item -LiteralPath $stage -Recurse -Force
Remove-Item -LiteralPath $payload -Force
$mb = [math]::Round((Get-Item $setup).Length / 1MB, 1)
Write-Host "المثبّت: $setup ($mb MB)"
