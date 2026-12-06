# مثبّت متجر مايكروسوفت: ملف EXE واحد (NSIS) بينتصّب بلا نت وبصمت (/S)، لكل مستخدم، ومعه المفسّر ومكوّن بايثون وZ3 والحزم.
# بيبني التوزيع بـdist.ps1 (نفس الملفات بالزبط) وبعدين «tauri bundle» عليها. ما بيوقّع إشي وما بيرفع إشي.
#   powershell -ExecutionPolicy Bypass -File editor\store.ps1 [-SkipBuild] [-ConfigOnly] [-Test] [-Out build/store]
#   -ConfigOnly  اكتب ملف الإعداد بس (بلا bundle): للفحص بدون أدوات التغليف
#   -Test        مثبّت للتجربة على جهاز التطوير: اسم ومعرّف مختلفين وبلا ربط امتدادات، فما بيلمس نسخة المستخدم
# أول مرة، tauri بينزّل من النت أدوات NSIS ومثبّت WebView2 الكامل (للتثبيت بلا نت) وبيحفظهم بـ %LOCALAPPDATA%\tauri.
param([switch]$SkipBuild, [switch]$ConfigOnly, [switch]$Test, [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'store'))
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$editor = $PSScriptRoot
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'dist-target') }
$release = Join-Path $env:CARGO_TARGET_DIR 'release'

# 1) ملفات التوزيع (البرامج، z3، الحزم، الأمثلة، الدروس، الرخص)
& (Join-Path $editor 'dist.ps1') -SkipBuild:$SkipBuild -Out $Out
$version = (Get-Content (Join-Path $editor 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
$folder = Join-Path $Out "nahj-$version"

# 2) كل ملف بالتوزيع غير المحرر نفسه بينحط بنفس مكانه جنبه (المحرر وlang0 بيدوّروا على جيرانهم)
$resources = [ordered]@{}
foreach ($f in Get-ChildItem -LiteralPath $folder -Recurse -File | Sort-Object FullName) {
    $relative = $f.FullName.Substring($folder.Length + 1)
    if ($relative -eq 'midad.exe') { continue }
    $resources[$f.FullName] = $relative.Replace('\', '/')
}

$config = [ordered]@{
    productName = 'نهج'
    bundle = [ordered]@{
        active = $true
        targets = @('nsis')
        resources = $resources
        windows = [ordered]@{
            webviewInstallMode = [ordered]@{ type = 'offlineInstaller'; silent = $true }
            nsis = [ordered]@{ installMode = 'currentUser'; languages = @('Arabic', 'English'); displayLanguageSelector = $false }
        }
    }
}
if ($Test) {
    $config.productName = 'نهج-تجربة'
    $config.identifier = 'app.nahj.editor.storetest'
    $config.bundle.fileAssociations = @()
}
$file = Join-Path $Out 'tauri.store.conf.json'
[IO.File]::WriteAllText($file, ($config | ConvertTo-Json -Depth 8), (New-Object Text.UTF8Encoding($false)))
Write-Host "إعداد المثبّت: $file ($($resources.Count) ملف جنب المحرر)"
if ($ConfigOnly) { return }

# 3) التغليف
Push-Location $editor
try {
    & cmd.exe /c npx --no-install tauri bundle --bundles nsis --config $file
    if ($LASTEXITCODE -ne 0) { throw "فشل tauri bundle ($LASTEXITCODE)" }
} finally { Pop-Location }
Get-ChildItem -LiteralPath (Join-Path $release 'bundle\nsis') -Filter '*.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1 |
    ForEach-Object { Write-Host ("المثبّت: {0}  {1:N1} MB  sha256 {2}" -f $_.FullName, ($_.Length / 1MB), (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()) }
