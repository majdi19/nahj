# يسوّي اختصار «مِداد» على سطح المكتب (PowerShell 5.1). ما بيشتغل لحاله: مجدي بيشغّله لما يريد.
# الاستعمال:  powershell -ExecutionPolicy Bypass -File editor\scripts\create-shortcut.ps1 [-Target مسار-midad.exe] [-Desktop مجلد] [-DryRun]
#   -DryRun  بيطبع شو رح يسوّي بدون ما يكتب أي إشي.
# بيكتب ملف .lnk واحد بمجلد سطح المكتب فقط: لا ريجستري ولا ارتباط ملفات. الأيقونة من الـexe نفسه (icon.ico مضمّن فيه عند البناء).
param(
    [string]$Target  = (Join-Path $env:USERPROFILE 'nahj\midad.exe'),
    [string]$Desktop = [Environment]::GetFolderPath('Desktop'),
    [string]$Name    = 'مِداد',
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Target)) { throw "ما لقيت $Target. ابنِ المحرر وانسخه أول (editor\build.ps1)." }
$lnk = Join-Path $Desktop ($Name + '.lnk')
if ($DryRun) {
    Write-Host "رح أكتب: $lnk"
    Write-Host "  الهدف: $Target"
    Write-Host "  مجلد العمل: $(Split-Path -Parent $Target)"
    Write-Host "  الأيقونة: $Target,0"
    return
}
if (Test-Path $lnk) { throw "الاختصار موجود: $lnk (احذفه بإيدك إذا بدك تعيد إنشاءه)" }
$sh = New-Object -ComObject WScript.Shell
$s = $sh.CreateShortcut($lnk)
$s.TargetPath = $Target
$s.WorkingDirectory = Split-Path -Parent $Target
$s.IconLocation = "$Target,0"
$s.Description = 'مِداد: محرر عربي أولًا للغة نهج'
$s.Save()
Write-Host "تم: $lnk"
