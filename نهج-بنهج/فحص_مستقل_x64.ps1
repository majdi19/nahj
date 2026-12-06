# فحص المترجم المستقل «نهج_x64.exe» بلا بايثون ولا Rust (نفس حالات «فحص_مستقل_x64.py»):
# مسارات عربية وبفراغات، رسائل الفشل ورمز الخروج، وإنه ما بيترك ملف ناقص.
#   powershell -NoProfile -ExecutionPolicy Bypass -File فحص_مستقل_x64.ps1 [-Compiler مترجم] [-Out مجلد]
#   الافتراضي «بذرة_x64\نهج_x64.exe». رمز الخروج 0 بس إذا كل الحالات انفحصت ونجحت.
param([string]$Compiler = '', [string]$Out = (Join-Path $env:TEMP 'nahj-x64-checks'))
. (Join-Path $PSScriptRoot 'مشترك_فحص_x64.ps1')

# عدد الحالات المتوقع: إذا نقصت حالة (انحذفت أو ما انفحصت) الفحص بيسقط
$expectedCases = 19

if (-not $Compiler) { $Compiler = Join-Path $PSScriptRoot 'بذرة_x64\نهج_x64.exe' }
$Compiler = Resolve-Full $Compiler
if (-not (Test-Path -LiteralPath $Compiler -PathType Leaf)) { Write-Host "المترجم مش موجود: $Compiler"; exit 1 }
$root = Join-Path (Resolve-Full $Out) 'standalone'
if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
$folder = Join-Path $root 'مجلد فيه فراغ وعربي'
New-Item -ItemType Directory -Force -Path $folder | Out-Null
$source = Join-Path $folder 'برنامج التجربة.nahj'
$exe = Join-Path $folder 'الناتج النهائي.exe'

$script:ran = 0
$script:failed = 0
function Check($name, $condition, $detail = '') {
    $script:ran++
    if ($condition) { Write-Host "  نجح  $name" }
    else { $script:failed++; Write-Host "  سقط  $name $detail" }
}
function Describe($r) { "رمز=$($r.Code) stdout=[$($utf8.GetString($r.Out))] stderr=[$($r.Err)]" }
function Write-Text($text) { [IO.File]::WriteAllBytes($source, $utf8.GetBytes($text)) }

$program = "اطبع `"مرحبا`"`nليكن س = 2 + 3`nاطبع س`n"
$want = $utf8.GetBytes("مرحبا`n5`n")
$variants = @(
    @{ Label = 'LF'; Bytes = [byte[]]$utf8.GetBytes($program) },
    @{ Label = 'CRLF وBOM'; Bytes = [byte[]](@(0xEF, 0xBB, 0xBF) + $utf8.GetBytes($program.Replace("`n", "`r`n"))) }
)
foreach ($variant in $variants) {
    [IO.File]::WriteAllBytes($source, $variant.Bytes)
    Remove-Item -LiteralPath $exe -Force -ErrorAction SilentlyContinue
    $r = Invoke-Exe $Compiler @($source, $exe) -Seconds 120
    Check "ترجمة بمسار عربي ($($variant.Label))" ($r.Code -eq 0 -and $r.Out.Length -eq 0 -and $r.Err -ceq '') (Describe $r)
    if (Test-Path -LiteralPath $exe) {
        $r = Invoke-Exe $exe
        Check "تشغيل الناتج ($($variant.Label))" ($r.Code -eq 0 -and (Test-SameBytes $r.Out $want)) (Describe $r)
    } else {
        Check "تشغيل الناتج ($($variant.Label))" $false 'ما في ناتج'
    }
}
$r = Invoke-Exe $Compiler @('برنامج التجربة.nahj', 'نسبي.EXE') -Directory $folder -Seconds 120
Check 'مسارات نسبية' ($r.Code -eq 0 -and (Test-Path -LiteralPath (Join-Path $folder 'نسبي.EXE'))) (Describe $r)

if (-not (Test-Path -LiteralPath $exe)) { Write-Host 'فشل: ما في ناتج سليم منكمّل عليه'; exit 1 }
$good = [IO.File]::ReadAllBytes($exe)

# لازم يفشل برسالة فيها «expect» على stderr، بلا stdout، وما يلمس الناتج السليم ولا يترك ملف مؤقت
function Check-Fails($name, [string[]]$arguments, [string]$expect) {
    $r = Invoke-Exe $Compiler $arguments -Seconds 120
    $same = Test-SameBytes ([IO.File]::ReadAllBytes($exe)) $good
    $left = @(Get-ChildItem -LiteralPath $folder -Force | Where-Object { $_.Name.EndsWith('.tmp-nahj') })
    $ok = $r.Code -ne $null -and $r.Code -ne 0 -and $r.Out.Length -eq 0 -and $r.Err.Contains($expect) -and $same -and $left.Count -eq 0
    Check $name $ok "$(Describe $r) الناتج_سليم=$same مؤقت=$($left.Count)"
    $line = $r.Err.Trim().Replace("`n", ' ⏎ ')
    if ($line.Length -gt 200) { $line = $line.Substring(0, 200) }
    Write-Host "        $line"
}

Check-Fails 'بلا وسطاء' @() 'الاستعمال'
Check-Fails 'وسيط واحد' @($source) 'الاستعمال'
Check-Fails 'مصدر مش موجود' @((Join-Path $folder 'ما في.nahj'), $exe) 'تعذّر فتح الملف'
Check-Fails 'المصدر مجلد' @($folder, $exe) 'تعذّر فتح الملف'
[IO.File]::WriteAllBytes($source, [byte[]]@(0xD8, 0xA7, 0xFF, 0xFE, 0x0A))
Check-Fails 'مش UTF-8' @($source, $exe) 'UTF-8'
Write-Text "اطبع عشوائي`n"
Check-Fails 'إشي مش مدعوم' @($source, $exe) 'عشوائي'
Write-Text "اطبع `"ناقص`n"
Check-Fails 'خطأ لفظي' @($source, $exe) 'خطأ [L007]'
Write-Text "إذا`n    اطبع (`n"
Check-Fails 'خطأ نحوي' @($source, $exe) 'خطأ [P004]'
Write-Text "اطبع غير_معرف`n"
Check-Fails 'اسم مش معروف' @($source, $exe) 'غير_معرف'
Write-Text $program
Check-Fails 'مجلد الناتج مش موجود' @($source, (Join-Path $folder 'لا\x.exe')) 'تعذّر إنشاء ملف الناتج'
Check-Fails 'الناتج مش exe (ما بينكتب فوق المصدر)' @($source, $source) 'يجب أن ينتهي اسم ملف الناتج'
Check 'المصدر ضل متل ما هو' (Test-SameBytes ([IO.File]::ReadAllBytes($source)) ($utf8.GetBytes($program)))
New-Item -ItemType Directory -Path (Join-Path $folder 'مجلد.exe') | Out-Null
Check-Fails 'الناتج مجلد' @($source, (Join-Path $folder 'مجلد.exe')) 'تعذّر وضع الناتج في مكانه'
Set-ItemProperty -LiteralPath $exe -Name IsReadOnly -Value $true
Check-Fails 'الناتج للقراءة فقط' @($source, $exe) 'تعذّر وضع الناتج في مكانه'
Set-ItemProperty -LiteralPath $exe -Name IsReadOnly -Value $false

Write-Host "انفحص: $($script:ran) من $expectedCases، سقط: $($script:failed)"
if ($script:ran -ne $expectedCases) { Write-Host 'فشل: عدد الحالات غير المتوقع'; exit 1 }
if ($script:failed) { exit 1 }
exit 0
