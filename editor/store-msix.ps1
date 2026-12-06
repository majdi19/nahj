# حزمة MSIX للمتجر من المحرر المبني (بلا بناء جديد): نفس ملفات dist.ps1 بالزبط + AppxManifest + الشعارات، makeappx، وتوقيع بشهادة تجريبية.
# ما بيثبّت إشي، وما بيفتح نافذة، وما بيرفع إشي، وما بيحط الشهادة بأي مخزن شهادات بالجهاز:
# الشهادة بتنعمل بالذاكرة، بتوقّع، والمفتاح الخاص بينمحى. بيضل بس الجزء العام (.cer) للي بدّه يجرّب على جهاز تجربة.
#   powershell -ExecutionPolicy Bypass -File editor\store-msix.ps1 [-Release build/install-target\release] [-Out build/store-msix]
#                                                                [-Publisher 'CN=Nahj Test'] [-Name Nahj.Editor.Test] [-NoSign]
#   -Release    مجلد midad.exe وlang0.exe وlang0-python.exe المبنيين
#   -Publisher  لازم يطابق «Publisher» حساب الشريك بالمتجر لما نرفع فعلًا (المتجر بيوقّع هو). التجريبي: CN=Nahj Test
#   -Name       هوية الحزمة. المتجر بيعطيها مع حجز الاسم (مثل 12345Noon.NahjEditor). التجريبي فيه .Test حتى ما يختلط
param(
    [string]$Release = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'install-target\release'),
    [string]$Out = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'store-msix'),
    [string]$Publisher = 'CN=Nahj Test',
    [string]$Name = 'Nahj.Editor.Test',
    [string]$PublisherDisplayName = 'نهج',
    [string]$DisplayName = 'مِداد',   # لازم يطابق الاسم المحجوز بـPartner Center
    [switch]$NoSign
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$editor = $PSScriptRoot
$kits = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64'
$makeappx = Join-Path $kits 'makeappx.exe'; $signtool = Join-Path $kits 'signtool.exe'
foreach ($t in $makeappx, $signtool) { if (-not (Test-Path -LiteralPath $t)) { throw "أداة ناقصة: $t (Windows SDK 10.0.26100.0)" } }
if ($Out -like "$env:USERPROFILE\nahj*") { throw 'مجلد الإخراج ما بيكون مجلد nahj الحقيقي' }
foreach ($f in 'midad.exe', 'lang0.exe', 'lang0-python.exe') { if (-not (Test-Path -LiteralPath (Join-Path $Release $f))) { throw "ناقص: $Release\$f" } }

# 1) ملفات التوزيع نفسها (dist.ps1 -SkipBuild بياخد من CARGO_TARGET_DIR\release)
$env:CARGO_TARGET_DIR = Split-Path -Parent $Release
$dist = Join-Path $Out 'dist'
& (Join-Path $editor 'dist.ps1') -SkipBuild -Out $dist
$version = (Get-Content (Join-Path $editor 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json).version
$src = Join-Path $dist "نهج-$version"

# 2) مجلد الحزمة: الملفات + Assets + AppxManifest.xml
$pkg = Join-Path $Out 'package'
if (Test-Path -LiteralPath $pkg) { throw 'اختر مجلد إخراج فارغًا لحزمة المتجر' }
Copy-Item -LiteralPath $src -Destination $pkg -Recurse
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
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="$($x::Escape($Name))" Publisher="$($x::Escape($Publisher))" Version="$msixVersion" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>$($x::Escape($DisplayName))</DisplayName>
    <PublisherDisplayName>$($x::Escape($PublisherDisplayName))</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
    <Description>محرر لغة نهج: لغة برمجة عربية بتشتغل وبتتحقق وبتتحوّل لبايثون.</Description>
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
    <Application Id="Nahj" Executable="مِداد.exe" EntryPoint="Windows.FullTrustApplication">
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
      </Extensions>
    </Application>
  </Applications>
</Package>
"@
[IO.File]::WriteAllText((Join-Path $pkg 'AppxManifest.xml'), $manifest, (New-Object Text.UTF8Encoding($false)))

# 3) التغليف (makeappx بيفحص المانيفست مقابل المخطط)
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
