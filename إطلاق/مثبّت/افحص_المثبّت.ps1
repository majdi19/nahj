# فحص المثبّت: تثبيت ← تشغيل ← ترقية بمكانها ← إزالة، بمجلد نظيف فيه عربي وفراغ.
# كل السجل بيروح لمفتاح فحص (HKCU\Software\NahjInstallTest) والاختصارات لمجلد فحص، فما بنلمس ربط ملفات مجدي ولا PATH تبعه.
# بلا أي نافذة (/quiet). الخروج 0 = كله تمام.
#   powershell -ExecutionPolicy Bypass -File إطلاق\مثبّت\افحص_المثبّت.ps1 -Setup build\installer\nahj-0.1.0-setup.exe
param([Parameter(Mandatory = $true)][string]$Setup, [string]$Work = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'installer-check'))
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$root = 'Software\NahjInstallTest'
$hk = "HKCU:\$root"
$base = Join-Path $Work 'مجلد فحص'
$dir = Join-Path $base 'برامج\نهج تجربة'
$lnks = Join-Path $base 'اختصارات'
$log = Join-Path $Work 'setup.log'
if (Test-Path $Work) { Remove-Item -LiteralPath $Work -Recurse -Force }
New-Item -ItemType Directory -Force -Path $lnks | Out-Null
if (Test-Path $hk) { Remove-Item -LiteralPath $hk -Recurse -Force }

$fails = 0
function Check($ok, $what) {
    if ($ok) { Write-Host "  تمام: $what" } else { Write-Host "  فشل: $what" -ForegroundColor Red; $script:fails++ }
}
function Run-Hidden($exe, $argList) {
    $p = Start-Process -FilePath $exe -ArgumentList $argList -WindowStyle Hidden -PassThru -Wait
    return $p.ExitCode
}
$common = @('/quiet', "/dir=`"$dir`"", "/regroot=$root", "/shortcutdir=`"$lnks`"", "/log=`"$log`"")

Write-Host '1) التثبيت'
$t = [Diagnostics.Stopwatch]::StartNew()
$rc = Run-Hidden $Setup $common
Check ($rc -eq 0) "المثبّت رجّع 0 (رجّع $rc، $([math]::Round($t.Elapsed.TotalSeconds,1)) ث)"
$modern = Test-Path -LiteralPath (Join-Path $dir 'مِداد.exe')
$editorName = if ($modern) { 'مِداد.exe' } else { 'midad.exe' }
$engineDir = if ($modern) { Join-Path $dir 'محرك' } else { $dir }
foreach ($f in $editorName, 'uninstall.exe', 'VERSION.txt') { Check (Test-Path -LiteralPath (Join-Path $dir $f)) "الملف $f" }
foreach ($f in 'nahj.exe', 'lang0.exe', 'nahj-x64.exe') { Check (Test-Path -LiteralPath (Join-Path $engineDir $f)) "الملف $f" }
$sampleExample = if ($modern) { 'أمثلة\02-فاتورة.nahj' } else { 'أمثلة\عرض\أزواج-الحروف\أزواج.nahj' }
Check (Test-Path -LiteralPath (Join-Path $dir $sampleExample)) 'مجلد الأمثلة'
Check (Test-Path -LiteralPath (Join-Path $dir 'مرجع\النحو.md')) 'المرجع'
if ($modern) {
    foreach ($f in 'ابدأ-هنا.md', 'دليل-البداية.pdf') { Check (Test-Path -LiteralPath (Join-Path $dir $f)) "الملف $f" }
    Check (-not (Test-Path -LiteralPath (Join-Path $dir 'تعلّم'))) 'المحتوى العام'
}
# مترجم x64 المثبَّت يبني مثال نافذة (بدون تشغيله: ما بنفتح نوافذ)
$wexe = Join-Path $Work 'أزواج.exe'
$p = Start-Process -FilePath (Join-Path $engineDir 'nahj-x64.exe') -ArgumentList "`"$(Join-Path $dir $sampleExample)`"", "`"$wexe`"" -WindowStyle Hidden -PassThru -Wait
Check ($p.ExitCode -eq 0 -and (Test-Path -LiteralPath $wexe)) "nahj-x64 يبني مثال الحزمة (رمز $($p.ExitCode))"
$midad = Join-Path $dir $editorName
foreach ($ext in '.nahj', '.نهج', '.noon') {
    Check ((Get-ItemProperty -LiteralPath "$hk\Classes\Applications\$editorName\SupportedTypes").PSObject.Properties.Name -contains $ext) "فتح باستخدام $ext"
    Check ((Get-ItemProperty -LiteralPath "$hk\Classes\$ext").'(default)' -eq 'Nahj.Source') "ربط $ext"
}
$cmd = (Get-ItemProperty -LiteralPath "$hk\Classes\Nahj.Source\shell\open\command").'(default)'
Check ($cmd -eq "`"$midad`" `"%1`"") "أمر الفتح: $cmd"
$path = (Get-ItemProperty -LiteralPath "$hk\Environment").Path
Check (($path -split ';') -contains $engineDir) 'المجلد بـPATH'
$un = Get-ItemProperty -LiteralPath "$hk\Microsoft\Windows\CurrentVersion\Uninstall\Nahj"
Check ($un.DisplayName -like 'نهج*') "صف الإزالة: $($un.DisplayName) $($un.DisplayVersion)"
$sh = New-Object -ComObject Shell.Application
foreach ($n in 'مِداد.lnk', 'مِداد (ابدأ).lnk') {
    $p = Join-Path $lnks $n
    $ok = Test-Path -LiteralPath $p
    if ($ok) { $tg = $sh.NameSpace($lnks).ParseName($n).GetLink.Path; $ok = ($tg -eq $midad) }
    Check $ok "اختصار $n ← $tg"
}

Write-Host '2) التشغيل (nahj.exe من مجلد التثبيت ببيئة PATH ويندوز بس)'
$prog = Join-Path $Work 'مرحبا.نهج'
[IO.File]::WriteAllText($prog, "اطبع(`"أهلا من المثبّت`")`n", (New-Object Text.UTF8Encoding($false)))
$psi = New-Object Diagnostics.ProcessStartInfo((Join-Path $engineDir 'nahj.exe'), "`"$prog`"")
$psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
$psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
$psi.StandardOutputEncoding = [Text.Encoding]::UTF8; $psi.StandardErrorEncoding = [Text.Encoding]::UTF8
$psi.EnvironmentVariables['PATH'] = "$env:WINDIR\system32;$env:WINDIR"
$p = [Diagnostics.Process]::Start($psi); $out = $p.StandardOutput.ReadToEnd(); $err = $p.StandardError.ReadToEnd(); $p.WaitForExit()
Check ($p.ExitCode -eq 0 -and $out -match 'أهلا من المثبّت') "nahj مرحبا.نهج ← «$($out.Trim())» $($err.Trim())"

Write-Host '3) ترقية بمكانها (نفس المثبّت مرة ثانية فوق القديم)'
$marker = Join-Path $dir 'ملف-قديم.tmp'
Set-Content -LiteralPath $marker -Value 'x'
$rc = Run-Hidden $Setup $common
Check ($rc -eq 0) "الترقية رجّعت 0 (رجّعت $rc)"
Check (-not (Test-Path $marker)) 'الملفات القديمة انشالت'
Check (Test-Path (Join-Path $engineDir 'nahj.exe')) 'nahj.exe موجود بعد الترقية'
$path = (Get-ItemProperty -LiteralPath "$hk\Environment").Path
Check ((($path -split ';') | Where-Object { $_ -eq $engineDir }).Count -eq 1) 'المجلد بـPATH مرة وحدة بس'
Check (-not (Get-ChildItem -LiteralPath (Split-Path $dir) | Where-Object { $_.Name -match '\.(new|old)-\d+$' })) 'ما ضل مجلدات مؤقتة'

Write-Host '4) الإزالة (من أمر «QuietUninstallString» المسجّل، زي ما بيعمل ويندوز)'
$q = (Get-ItemProperty -LiteralPath "$hk\Microsoft\Windows\CurrentVersion\Uninstall\Nahj").QuietUninstallString
if ($q -match '^"([^"]+)"\s*(.*)$') {
    $rc = Run-Hidden $Matches[1] "$($Matches[2]) /log=`"$log`""
    Check ($rc -eq 0) "المزيل رجّع 0 (رجّع $rc)"
} else { Check $false "أمر الإزالة غريب: $q" }
Start-Sleep -Seconds 5   # المزيل بيحذف حاله بعد ما يطلع
Check (-not (Test-Path -LiteralPath $dir)) 'مجلد التثبيت انشال'
foreach ($ext in '.nahj', '.نهج') { Check (-not (Test-Path -LiteralPath "$hk\Classes\$ext")) "ربط $ext انشال" }
Check (-not (Test-Path -LiteralPath "$hk\Classes\Nahj.Source")) 'Nahj.Source انشال'
$path = (Get-ItemProperty -LiteralPath "$hk\Environment" -ErrorAction SilentlyContinue).Path
Check (-not (($path -split ';') -contains $engineDir)) 'المجلد طلع من PATH'
Check (-not (Test-Path -LiteralPath "$hk\Microsoft\Windows\CurrentVersion\Uninstall\Nahj")) 'صف الإزالة انشال'
Check (-not (Get-ChildItem -LiteralPath $lnks)) 'الاختصارات انشالت'

Remove-Item -LiteralPath $hk -Recurse -Force -ErrorAction SilentlyContinue
if ($fails -eq 0) { Write-Host 'كله تمام' -ForegroundColor Green; exit 0 }
Write-Host "فشل $fails فحص (السجل: $log)" -ForegroundColor Red; exit 1
