# حزمة MSIX للمتجر من المحرر المبني (بلا بناء جديد): نفس ملفات dist.ps1 بالزبط + AppxManifest + الشعارات، makeappx.
# ما بيثبّت إشي، وما بيفتح نافذة، وما بيرفع إشي، وما بيحط الشهادة بأي مخزن شهادات بالجهاز.
#
# وضعان:
#   (افتراضي) وضع المتجر: الهوية من editor\store-identity.json (بيعبّيها مجدي من Partner Center). بلا توقيع، لأنه المتجر بيوقّع بنفسه.
#             بيرفض يشتغل إذا بقي أي قيمة فيها __PASTE_ أو الشكل غلط، حتى ما تطلع حزمة بهوية مش حقيقية.
#   -Test     هوية تجريبية (Nahj.Editor.Test / CN=Nahj Test) وتوقيع بشهادة بالذاكرة (المفتاح الخاص بينمحى، بيضل الجزء العام .cer)
#             للتجربة المحلية فقط (sideload على جهاز تجربة). ما بتنرفع للمتجر.
#
#   powershell -ExecutionPolicy Bypass -File editor\store-msix.ps1 -Source <نهج-0.5.0> -Version 0.5.0 -Out <مجلد فاضي>            (وضع المتجر)
#   powershell -ExecutionPolicy Bypass -File editor\store-msix.ps1 -Source <نهج-0.5.0> -Version 0.5.0 -Out <مجلد فاضي> -Test      (تجريبي)
#   -Release    مجلد midad.exe وlang0.exe وlang0-python.exe المبنيين (بدل -Source)
#   -Source     مجلد توزيع جاهز (مثلًا نهج-<إصدار> من scripts\make_release.ps1) بدل بناء التوزيع بـdist.ps1؛ معه -Version (رقم ثلاثي مثل 0.5.0)
#   -IdentityFile  ملف الهوية (الافتراضي editor\store-identity.json)
#   -Name / -Publisher / -PublisherDisplayName / -DisplayName  بتتغلّب على الملف إذا انعطت (للتجارب)
#   -NoSign     بلا توقيع (وضع المتجر دايمًا بلا توقيع؛ مع -Test بيوقّع إلا إذا انعطى هاد)
param(
    [string]$Release = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'install-target\release'),
    [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'store-msix'),
    [string]$IdentityFile,
    [string]$Publisher,
    [string]$Name,
    [string]$PublisherDisplayName,
    [string]$DisplayName,   # لازم يطابق الاسم المحجوز بـPartner Center
    [string]$Source,
    [string]$Version,
    [switch]$Test,
    [switch]$NoSign
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$editor = $PSScriptRoot

# هوية الحزمة: تجريبية (-Test) أو من store-identity.json، وأي قيمة انعطت بسطر الأوامر بتتغلّب
if ($Test) {
    $id = @{ Name = 'Nahj.Editor.Test'; Publisher = 'CN=Nahj Test'; PublisherDisplayName = 'نهج'; DisplayName = 'مِداد' }
} else {
    if (-not $IdentityFile) { $IdentityFile = Join-Path $editor 'store-identity.json' }
    if (-not (Test-Path -LiteralPath $IdentityFile)) { throw "ما لقيت ملف الهوية: $IdentityFile" }
    $json = Get-Content -LiteralPath $IdentityFile -Raw -Encoding UTF8 | ConvertFrom-Json
    $id = @{ Name = $json.Name; Publisher = $json.Publisher; PublisherDisplayName = $json.PublisherDisplayName; DisplayName = $json.DisplayName }
}
if ($PSBoundParameters.ContainsKey('Name')) { $id.Name = $Name }
if ($PSBoundParameters.ContainsKey('Publisher')) { $id.Publisher = $Publisher }
if ($PSBoundParameters.ContainsKey('PublisherDisplayName')) { $id.PublisherDisplayName = $PublisherDisplayName }
if ($PSBoundParameters.ContainsKey('DisplayName')) { $id.DisplayName = $DisplayName }
$Name = $id.Name; $Publisher = $id.Publisher; $PublisherDisplayName = $id.PublisherDisplayName; $DisplayName = $id.DisplayName
if (-not $Test) {
    # وضع المتجر: لا هوية ناقصة ولا قيمة بقيت placeholder
    foreach ($k in 'Name', 'Publisher', 'PublisherDisplayName', 'DisplayName') {
        if ([string]::IsNullOrWhiteSpace($id[$k]) -or $id[$k] -like '*__PASTE_*') { throw "القيمة «$k» لسا ما انعبّت. افتح editor\store-identity.json والصق القيمة من Partner Center (صفحة Product identity)." }
    }
    if ($Name -notmatch '^[-.A-Za-z0-9]{3,50}$') { throw "Name غلط ($Name): حروف إنجليزية وأرقام ونقطة وشرطة، من 3 إلى 50. انسخه بالزبط من Package/Identity/Name" }
    if ($Publisher -notmatch '^CN=') { throw "Publisher غلط ($Publisher): لازم يبدأ بـ CN= . انسخه بالزبط من Package/Identity/Publisher" }
    $NoSign = [switch]$true   # المتجر بيوقّع بنفسه
}
$kits = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64'
$makeappx = Join-Path $kits 'makeappx.exe'; $signtool = Join-Path $kits 'signtool.exe'
foreach ($t in $makeappx, $signtool) { if (-not (Test-Path -LiteralPath $t)) { throw "أداة ناقصة: $t (Windows SDK 10.0.26100.0)" } }
if ($Out -like "$env:USERPROFILE\nahj*") { throw 'مجلد الإخراج ما بيكون مجلد nahj الحقيقي' }
if ($Source) {
    if (-not (Test-Path -LiteralPath (Join-Path $Source 'مِداد.exe'))) { throw "ما في مِداد.exe بـ $Source" }
    if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'مع -Source لازم -Version بالشكل 0.5.0' }
} else {
    foreach ($f in 'midad.exe', 'lang0.exe', 'lang0-python.exe') { if (-not (Test-Path -LiteralPath (Join-Path $Release $f))) { throw "ناقص: $Release\$f" } }
}

# 1) ملفات التوزيع نفسها (dist.ps1 -SkipBuild بياخد من CARGO_TARGET_DIR\release)، أو مجلد جاهز بـ-Source
if ($Source) {
    $src = (Resolve-Path -LiteralPath $Source).Path
    $version = $Version
} else {
    $env:CARGO_TARGET_DIR = Split-Path -Parent $Release
    $dist = Join-Path $Out 'dist'
    & (Join-Path $editor 'dist.ps1') -SkipBuild -Out $dist
    $version = (Get-Content (Join-Path $editor 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
    $src = Join-Path $dist "نهج-$version"
}

# 2) مجلد الحزمة: الملفات + Assets + AppxManifest.xml
$pkg = Join-Path $Out 'package'
if (Test-Path -LiteralPath $pkg) { throw 'اختر مجلد إخراج فارغًا لحزمة المتجر' }
Copy-Item -LiteralPath $src -Destination $pkg -Recurse

# 2أ) المتجر بيطلب أسماء ASCII لكل ملف ومجلد جوّا الحزمة (العربي بس بنصوص العرض وبمحتوى الملفات). بنعيد التسمية هون على نسخة الحزمة بس،
# فمثبّت setup.exe وملف zip بيضلوا بأسماؤهم العربية. الخريطة بـeditor\store-ascii-map.json.
#   - محرك\* بينتقل لجذر الحزمة: المحرر بيدوّر على lang0.exe وnahj-x64.exe جنب نفسه إذا ما لقاهم بمحرك\، وlang0 وz3 وبايثون بيدوّروا جنب exe تبعهم
#   - حزم\NAME\NAME.nahj بتصير packs\slug\slug.nahj مع packs\names.txt (سطر «NAME=slug»): lang0 بيقرأه (src/packs.rs)، فـ«استخدم NAME» بتضل بالاسم العربي
$amap = Get-Content -LiteralPath (Join-Path $editor 'store-ascii-map.json') -Raw -Encoding UTF8 | ConvertFrom-Json
function ConvertTo-Table($o) { $h = @{}; foreach ($p in $o.PSObject.Properties) { $h[$p.Name] = [string]$p.Value }; $h }
function Rename-ByStem([string]$dir, [string]$newDir, $table, [string]$what) {
    New-Item -ItemType Directory -Force -Path $newDir | Out-Null
    foreach ($f in Get-ChildItem -LiteralPath $dir -File) {
        $dot = $f.Name.IndexOf('.')
        $stem = if ($dot -ge 0) { $f.Name.Substring(0, $dot) } else { $f.Name }
        $rest = if ($dot -ge 0) { $f.Name.Substring($dot) } else { '' }
        if ($stem -cmatch '^[\x00-\x7F]+$') { $new = $f.Name }
        elseif ($table.ContainsKey($stem)) { $new = $table[$stem] + $rest }
        else { throw "$what بلا اسم ASCII بـstore-ascii-map.json: $($f.Name)" }
        Move-Item -LiteralPath $f.FullName -Destination (Join-Path $newDir $new)
    }
    Remove-Item -LiteralPath $dir -Recurse -Force
}
$engineDir = Join-Path $pkg 'محرك'
if (-not (Test-Path -LiteralPath $engineDir)) { throw 'ما في مجلد محرك بالتوزيع' }
Remove-Item -LiteralPath (Join-Path $pkg 'حزم') -Recurse -Force                    # نسخة التصفح: المحرك بيقرأ محرك\حزم (نفس الملفات)
Move-Item -LiteralPath (Join-Path $engineDir 'حزم') -Destination (Join-Path $pkg 'حزم')
foreach ($i in Get-ChildItem -LiteralPath $engineDir -Force) { Move-Item -LiteralPath $i.FullName -Destination $pkg }
Remove-Item -LiteralPath $engineDir -Force
# الحزم
$packMap = ConvertTo-Table $amap.packs; $packFiles = ConvertTo-Table $amap.packFiles
$packsOld = Join-Path $pkg 'حزم'; $packsNew = Join-Path $pkg 'packs'
New-Item -ItemType Directory -Path $packsNew | Out-Null
$index = @()
foreach ($d in Get-ChildItem -LiteralPath $packsOld -Directory) {
    if (-not $packMap.ContainsKey($d.Name)) { throw "حزمة بلا اسم ASCII بـstore-ascii-map.json: $($d.Name)" }
    $slug = $packMap[$d.Name]; $to = Join-Path $packsNew $slug
    New-Item -ItemType Directory -Path $to | Out-Null
    foreach ($f in Get-ChildItem -LiteralPath $d.FullName -File) {
        if ($f.Name -eq "$($d.Name).nahj") { $new = "$slug.nahj" }
        elseif ($packFiles.ContainsKey($f.Name)) { $new = $packFiles[$f.Name] }
        else { throw "ملف حزمة بلا اسم ASCII: $($d.Name)\$($f.Name)" }
        Move-Item -LiteralPath $f.FullName -Destination (Join-Path $to $new)
    }
    if (-not (Test-Path -LiteralPath (Join-Path $to "$slug.nahj"))) { throw "الحزمة $($d.Name) بلا ملفها $slug.nahj" }
    $index += "$($d.Name)=$slug"
}
[IO.File]::WriteAllText((Join-Path $packsNew 'names.txt'), (($index -join "`n") + "`n"), (New-Object Text.UTF8Encoding($false)))
$pi = $amap.packIndex
if (Test-Path -LiteralPath (Join-Path $packsOld $pi.from)) { Move-Item -LiteralPath (Join-Path $packsOld $pi.from) -Destination (Join-Path $packsNew $pi.to) }
Remove-Item -LiteralPath $packsOld -Recurse -Force
# الأمثلة والمرجع والوثائق والمحرر
Rename-ByStem (Join-Path $pkg 'أمثلة') (Join-Path $pkg 'examples') (ConvertTo-Table $amap.examples) 'مثال'
Rename-ByStem (Join-Path $pkg 'مرجع') (Join-Path $pkg 'reference') (ConvertTo-Table $amap.reference) 'ملف مرجع'
$docsDir = Join-Path $pkg 'docs'; New-Item -ItemType Directory -Path $docsDir | Out-Null
$docMap = ConvertTo-Table $amap.docs
foreach ($k in $docMap.Keys) { Move-Item -LiteralPath (Join-Path $pkg $k) -Destination (Join-Path $docsDir $docMap[$k]) }
foreach ($k in $amap.skip) { Remove-Item -LiteralPath (Join-Path $pkg $k) -Force }   # التثبيت.md: شرح المثبّت وSmartScreen، مش لحزمة المتجر
$start = Join-Path $docsDir 'start-here.md'
$t = [IO.File]::ReadAllText($start, [Text.Encoding]::UTF8)
$t = $t.Replace('(دليل-البداية.pdf)', '(starter-guide.pdf)').Replace('(مرجع/النحو.md)', '(../reference/syntax.md)').Replace('(سياسة-الاسم-والشعار.md)', '(name-and-logo-policy.md)')
[IO.File]::WriteAllText($start, $t, (New-Object Text.UTF8Encoding($false)))
Move-Item -LiteralPath (Join-Path $pkg $amap.mainExe.from) -Destination (Join-Path $pkg $amap.mainExe.to)
$assets = Join-Path $pkg 'Assets'
New-Item -ItemType Directory -Force -Path $assets | Out-Null
# الشعارات بكل المقاسات (scale-100/200/400 وtargetsize مع unplated): بتتولّد بـpython editor/scripts/make-icon.py
# المانيفست بيذكر الاسم بلا مقاس (Assets\X.png)، وresources.pri (makepri تحت) بيدلّ ويندوز على النسخة المناسبة
$storeAssets = Join-Path $editor 'store-assets'
if (-not (Test-Path -LiteralPath (Join-Path $storeAssets 'Wide310x150Logo.scale-100.png'))) { throw 'الشعارات ناقصة: شغّل python editor/scripts/make-icon.py' }
Copy-Item -Path (Join-Path $storeAssets '*.png') -Destination $assets -Force
$v4 = ($version -split '\.') + @('0', '0', '0', '0') | Select-Object -First 4   # MSIX بدّه 4 أرقام، والأخير 0 للمتجر
$msixVersion = ($v4 -join '.')
$x = [Security.SecurityElement]   # تهريب XML
$manifest = @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap uap5 rescap">
  <Identity Name="$($x::Escape($Name))" Publisher="$($x::Escape($Publisher))" Version="$msixVersion" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>$($x::Escape($DisplayName))</DisplayName>
    <PublisherDisplayName>$($x::Escape($PublisherDisplayName))</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
    <Description>محرر للغة نهج: لغة برمجة بكلمات عربية، تُشغَّل برامجها وتُفحص داخل المحرر.</Description>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources>
    <Resource Language="ar" />
    <Resource Language="en-us" />
  </Resources>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
  <Applications>
    <Application Id="Nahj" Executable="Midad.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="$($x::Escape($DisplayName))" Description="محرر لغة نهج" BackgroundColor="transparent"
                          Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png">
        <uap:DefaultTile Square71x71Logo="Assets\Square71x71Logo.png" Wide310x150Logo="Assets\Wide310x150Logo.png" Square310x310Logo="Assets\Square310x310Logo.png" ShortName="$($x::Escape($DisplayName))" />
        <uap:SplashScreen Image="Assets\SplashScreen.png" BackgroundColor="#f4ead7" />
      </uap:VisualElements>
      <Extensions>
        <uap:Extension Category="windows.fileTypeAssociation">
          <uap:FileTypeAssociation Name="nahj">
            <uap:DisplayName>ملف نهج</uap:DisplayName>
            <uap:SupportedFileTypes>
              <uap:FileType>.nahj</uap:FileType>
              <uap:FileType>.نهج</uap:FileType>
              <uap:FileType>.noon</uap:FileType>
              <uap:FileType>.l0</uap:FileType>
            </uap:SupportedFileTypes>
          </uap:FileTypeAssociation>
        </uap:Extension>
        <!-- أوامر الطرفية: كتابة nahj أو lang0 بأي طرفية بتشغّل المحرك المشحون (برنامج طرفية، مش نافذة). uap5 بيتطلب 10.0.16299 وأقل إصدار عنا 10.0.17763 -->
        <uap5:Extension Category="windows.appExecutionAlias" Executable="nahj.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias>
            <uap5:ExecutionAlias Alias="nahj.exe" />
          </uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
    <!-- lang0: الاسم القديم للمحرك (نفس nahj.exe). الامتداد appExecutionAlias بيتعلن مرة وحدة لكل Application، فصار له Application مخفي (AppListEntry=none) بلا أيقونة بقائمة ابدأ -->
    <Application Id="Lang0" Executable="lang0.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="lang0" Description="محرك لغة نهج (طرفية)" BackgroundColor="transparent" AppListEntry="none"
                          Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png" />
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="lang0.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias>
            <uap5:ExecutionAlias Alias="lang0.exe" />
          </uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
"@
[IO.File]::WriteAllText((Join-Path $pkg 'AppxManifest.xml'), $manifest, (New-Object Text.UTF8Encoding($false)))

# فحص دخاني على الترتيب الجديد: المحرك لازم يلاقي الحزم بأسمائها ASCII (src/packs.rs). حزمة مجموعات اسمها كمان اسم مكتبة بايثون،
# فبتمرّ على مكوّن بايثون: فبتفحص إنه هو كمان جديد. محرك قديم بلا الدعم بيوقف هون بدل ما يطلع حزمة مكسورة.
function Test-PackLayout([string]$engine, [string]$slug) {
    $dirPack = Join-Path $pkg "packs\$slug"
    $psi = New-Object Diagnostics.ProcessStartInfo $engine
    $psi.Arguments = '"' + (Join-Path $dirPack 'example.nahj') + '"'
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.RedirectStandardInput = $true
    $psi.StandardOutputEncoding = [Text.Encoding]::UTF8; $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
    $psi.EnvironmentVariables['PATH'] = "$env:SystemRoot\System32;$env:SystemRoot"
    $pr = [Diagnostics.Process]::Start($psi); $pr.StandardInput.Close()
    $o = $pr.StandardOutput.ReadToEndAsync(); $e = $pr.StandardError.ReadToEndAsync()
    if (-not $pr.WaitForExit(60000)) { try { $pr.Kill() } catch {}; throw "مهلة فحص الحزمة $slug" }
    $want = ([IO.File]::ReadAllText((Join-Path $dirPack 'example.out'), [Text.Encoding]::UTF8)).Replace("`r`n", "`n").TrimEnd()
    if ($o.Result.Replace("`r`n", "`n").TrimEnd() -ne $want) { throw "فحص الترتيب ASCII فشل لحزمة $slug (المحرك قديم بلا دعم packs\names.txt؟):`n$($e.Result)" }
}
Test-PackLayout (Join-Path $pkg 'nahj.exe') 'sorting'
Test-PackLayout (Join-Path $pkg 'nahj.exe') 'sets'
Write-Host 'فحص دخاني للحزم بالأسماء ASCII: تمام'

# 3) التغليف (makeappx بيفحص المانيفست مقابل المخطط)
# شرط المتجر: لا اسم ملف أو مجلد غير ASCII جوّا الحزمة
$bad = Get-ChildItem -LiteralPath $pkg -Recurse -Force | Where-Object { $_.FullName.Substring($pkg.Length) -match '[^\x00-\x7F]' }
if ($bad) { throw ("أسماء غير ASCII جوّا الحزمة:`n" + (($bad | Select-Object -First 20 | ForEach-Object { $_.FullName.Substring($pkg.Length) }) -join "`n")) }
$msix = Join-Path $Out "nahj-$msixVersion-x64.msix"
if (Test-Path -LiteralPath $msix) { Remove-Item -LiteralPath $msix -Force }
# فهرس الموارد (resources.pri): بيربط Assets\X.png بنسخها المقاسة. اللغات نفس <Resources> بالمانيفست
$makepri = Join-Path $kits 'makepri.exe'
$priConfig = Join-Path $Out 'priconfig.xml'
& $makepri createconfig /cf $priConfig /dq 'ar_en-US' /pv 10.0.0 /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "فشل makepri createconfig ($LASTEXITCODE)" }
# حزمة وحدة مش bundle: كل المقاسات بنفس resources.pri (الإعداد الافتراضي بيفصل scale-200/400 لحزم موارد ما بتنشحن هون)
$cfg = [IO.File]::ReadAllText($priConfig) -replace '(?s)\s*<packaging>.*?</packaging>', ''
[IO.File]::WriteAllText($priConfig, $cfg, (New-Object Text.UTF8Encoding($false)))
& $makepri new /pr $pkg /cf $priConfig /mn (Join-Path $pkg 'AppxManifest.xml') /of (Join-Path $pkg 'resources.pri') /o | Where-Object { $_ -match 'error|warning' }
if ($LASTEXITCODE -ne 0) { throw "فشل makepri new ($LASTEXITCODE)" }
& $makeappx pack /d $pkg /p $msix /o | Where-Object { $_ -match 'error|Succeeded|succeeded' }
if ($LASTEXITCODE -ne 0) { throw "فشل makeappx ($LASTEXITCODE)" }

# 4) توقيع تجريبي: شهادة بالذاكرة (ما بتنحط بأي مخزن)، والمفتاح الخاص بينمحى بعد التوقيع
if (-not $NoSign) {
    Add-Type -AssemblyName System.Security
    $rsa = [Security.Cryptography.RSA]::Create(3072)
    $req = New-Object Security.Cryptography.X509Certificates.CertificateRequest($Publisher, $rsa, [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1)
    $req.CertificateExtensions.Add((New-Object Security.Cryptography.X509Certificates.X509BasicConstraintsExtension($false, $false, 0, $true)))
    $eku = New-Object Security.Cryptography.OidCollection; [void]$eku.Add((New-Object Security.Cryptography.Oid '1.3.6.1.5.5.7.3.3'))   # توقيع كود
    $req.CertificateExtensions.Add((New-Object Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension($eku, $false)))
    $req.CertificateExtensions.Add((New-Object Security.Cryptography.X509Certificates.X509KeyUsageExtension([Security.Cryptography.X509Certificates.X509KeyUsageFlags]::DigitalSignature, $true)))
    $cert = $req.CreateSelfSigned([DateTimeOffset]::Now.AddMinutes(-5), [DateTimeOffset]::Now.AddDays(30))
    $pw = [Guid]::NewGuid().ToString('N')
    $pfx = Join-Path ([IO.Path]::GetTempPath()) ("nahj-msix-" + [Guid]::NewGuid().ToString('N') + '.pfx')
    try {
        [IO.File]::WriteAllBytes($pfx, $cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Pfx, $pw))
        & $signtool sign /q /fd SHA256 /f $pfx /p $pw $msix
        if ($LASTEXITCODE -ne 0) { throw "فشل signtool ($LASTEXITCODE)" }
    } finally { if (Test-Path -LiteralPath $pfx) { Remove-Item -LiteralPath $pfx -Force } }
    $cer = Join-Path $Out 'nahj-test-signing.cer'
    [IO.File]::WriteAllBytes($cer, $cert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
    Write-Host "شهادة التجربة (عامة بس، 30 يوم): $cer  بصمة $($cert.Thumbprint)"
}

$f = Get-Item -LiteralPath $msix
Write-Host ("الحزمة: {0}  {1:N1} MB  sha256 {2}" -f $f.FullName, ($f.Length / 1MB), (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower())
