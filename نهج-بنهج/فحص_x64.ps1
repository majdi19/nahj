# الـ25 («البرامج-الـ25.txt») وبرامج «قياس_x64\»: بيترجم كل برنامج بالمترجم المستقل وبيقارن stdout (بايت بايت)
# ورمز الخروج مع المتوقع المحفوظ بـ«متوقع_x64\». بلا بايثون ولا Rust وقت الفحص.
#   powershell -NoProfile -ExecutionPolicy Bypass -File فحص_x64.ps1 [-Compiler مترجم] [-Out مجلد]
#   توليد المتوقع من محرك Rust (بس لما يتغيّر برنامج أو ينضاف):  ... -File فحص_x64.ps1 -Generate مسار\lang0.exe
# «متوقع_x64\الفهرس.txt»: المجموعة، البرنامج، رمز الخروج، الحالة (مفصولين بـTab). الحالة:
#   مطابق (نفس المحرك)، وقف (رمز 70 بالتشغيل وstdout بداية المتوقع)، مرفوض (رفض بالترجمة بلا ناتج).
# بيسقط إذا: حالة ساءت أو تغيّرت، أو أي حالة ناقصة (برنامج بلا متوقع، متوقع بلا برنامج، ملف .out ناقص أو زايد).
# حالة تحسّنت لـ«مطابق» ما بتسقّط، بس بتنطبع حتى يتحدّث الفهرس.
param([string]$Compiler = '', [string]$Out = (Join-Path $env:TEMP 'nahj-x64-checks'), [string]$Generate = '')
. (Join-Path $PSScriptRoot 'مشترك_فحص_x64.ps1')

$here = $PSScriptRoot
$repo = Split-Path -Parent $here
$expected = Join-Path $here 'متوقع_x64'
$manifest = Join-Path $expected 'الفهرس.txt'
$groups = @('25', 'قياس')

# البرامج الموجودة هلأ: المفتاح «المجموعة|المسار من جذر المشروع»
$programs = [ordered]@{}
foreach ($line in [IO.File]::ReadAllLines((Join-Path $here 'البرامج-الـ25.txt'), $utf8)) {
    $line = $line.Trim()
    if ($line -and -not $line.StartsWith('#')) { $programs["25|$line"] = $true }
}
$twentyFive = $programs.Count
$own = @(Get-ChildItem -LiteralPath (Join-Path $here 'قياس_x64') -Filter '*.nahj' | ForEach-Object { $_.Name })
[Array]::Sort($own, [StringComparer]::Ordinal)
foreach ($name in $own) { $programs["قياس|نهج-بنهج/قياس_x64/$name"] = $true }

function Source-Path($key) { Join-Path $repo ($key.Split('|')[1].Replace('/', '\')) }
function Expected-Path($key) { $parts = $key.Split('|'); Join-Path $expected ($parts[0] + '\' + (Split-Path -Leaf $parts[1]) + '.out') }

$cases = [ordered]@{}
if (Test-Path -LiteralPath $manifest) {
    foreach ($line in [IO.File]::ReadAllLines($manifest, $utf8)) {
        if (-not $line -or $line.StartsWith('#')) { continue }
        $f = $line.Split("`t")
        if ($f.Length -ne 4 -or @('مطابق', 'وقف', 'مرفوض') -cnotcontains $f[3]) { Write-Host "فشل: سطر غلط بالفهرس: $line"; exit 1 }
        $cases[$f[0] + '|' + $f[1]] = @{ Code = [int]$f[2]; State = $f[3] }
    }
} elseif (-not $Generate) { Write-Host "فشل: الفهرس مش موجود: $manifest"; exit 1 }

if ($Generate) {
    $engine = Resolve-Full $Generate
    foreach ($group in $groups) {
        $dir = Join-Path $expected $group
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        Get-ChildItem -LiteralPath $dir -Filter '*.out' | Remove-Item -Force
    }
    $lines = New-Object Collections.Generic.List[string]
    $lines.Add("# مولّد بـ«فحص_x64.ps1 -Generate»: المجموعة، البرنامج، رمز الخروج عند المحرك، حالة x64 المتوقعة")
    foreach ($key in $programs.Keys) {
        $r = Invoke-Exe $engine @((Source-Path $key))
        if ($r.Code -eq $null) { Write-Host "فشل: مهلة المحرك على $key"; exit 1 }
        [IO.File]::WriteAllBytes((Expected-Path $key), $r.Out)
        $state = 'مطابق'
        if ($cases.Contains($key)) { $state = $cases[$key].State }
        $lines.Add($key.Replace('|', "`t") + "`t" + $r.Code + "`t" + $state)
    }
    [IO.File]::WriteAllText($manifest, (($lines -join "`n") + "`n"), $utf8)
    Write-Host "انكتب المتوقع لـ$($programs.Count) برنامج بـ$expected"
    exit 0
}

if (-not $Compiler) { $Compiler = Join-Path $here 'بذرة_x64\نهج_x64.exe' }
$Compiler = Resolve-Full $Compiler
if (-not (Test-Path -LiteralPath $Compiler -PathType Leaf)) { Write-Host "المترجم مش موجود: $Compiler"; exit 1 }
$work = Join-Path (Resolve-Full $Out) 'programs'
New-Item -ItemType Directory -Force -Path $work | Out-Null

# النواقص أول: أي حالة ناقصة بتسقّط الفحص
$missing = New-Object Collections.Generic.List[string]
if ($twentyFive -ne 25) { $missing.Add("قائمة الـ25 فيها $twentyFive برنامج") }
if (-not $own.Count) { $missing.Add('ما في برامج بـ«قياس_x64»') }
foreach ($key in $programs.Keys) { if (-not $cases.Contains($key)) { $missing.Add("برنامج بلا متوقع بالفهرس: $key") } }
foreach ($key in $cases.Keys) {
    if (-not $programs.Contains($key)) { $missing.Add("حالة بالفهرس وبرنامجها مش بالقائمة: $key") }
    elseif (-not (Test-Path -LiteralPath (Source-Path $key))) { $missing.Add("برنامج مش موجود: $key") }
    if (-not (Test-Path -LiteralPath (Expected-Path $key))) { $missing.Add("ملف المتوقع ناقص: $key") }
}
$known = @($cases.Keys | ForEach-Object { Expected-Path $_ })
foreach ($group in $groups) {
    foreach ($file in @(Get-ChildItem -LiteralPath (Join-Path $expected $group) -Filter '*.out' -ErrorAction SilentlyContinue)) {
        if ($known -notcontains $file.FullName) { $missing.Add("ملف متوقع بلا حالة بالفهرس: $($file.FullName)") }
    }
}
foreach ($m in $missing) { Write-Host "  ناقص  $m" }

$failed = 0
$number = 0
$match = @{ '25' = 0; 'قياس' = 0 }
$total = @{ '25' = 0; 'قياس' = 0 }
foreach ($key in $cases.Keys) {
    $number++
    $group = $key.Split('|')[0]
    $total[$group]++
    $path = Source-Path $key
    if (-not (Test-Path -LiteralPath $path) -or -not (Test-Path -LiteralPath (Expected-Path $key))) { $failed++; continue }
    $case = $cases[$key]
    $want = [IO.File]::ReadAllBytes((Expected-Path $key))
    $exe = Join-Path $work ('p{0:d2}.exe' -f $number)
    Remove-Item -LiteralPath $exe -Force -ErrorAction SilentlyContinue
    $c = Invoke-Exe $Compiler @($path, $exe) -Seconds 300
    $detail = ''
    if ($c.Code -eq $null) { $state = 'مختلف'; $detail = 'مهلة الترجمة' }
    elseif ($c.Code -ne 0) {
        $detail = ($c.Err.Trim() -split "`n")[0]
        if (Test-Path -LiteralPath $exe) { $state = 'مختلف'; $detail = "المترجم فشل وترك ملف. $detail" } else { $state = 'مرفوض' }
    } else {
        $r = Invoke-Exe $exe
        if ($r.Code -eq $case.Code -and (Test-SameBytes $r.Out $want)) { $state = 'مطابق' }
        else {
            $prefix = $r.Out.Length -le $want.Length
            if ($prefix -and $r.Out.Length) { $prefix = Test-SameBytes $r.Out ([byte[]]$want[0..($r.Out.Length - 1)]) }
            if ($r.Code -eq 70 -and $prefix) { $state = 'وقف' } else { $state = 'مختلف' }
            $detail = "رمز $($r.Code) مقابل $($case.Code)، $($r.Out.Length) بايت مقابل $($want.Length). $($r.Err.Trim())"
        }
    }
    if ($state -ceq 'مطابق') { $match[$group]++ }
    $ok = $state -ceq $case.State -or $state -ceq 'مطابق'
    if (-not $ok) { $failed++ }
    $note = ''
    if (-not $ok) { $note = "<< سقط (المتوقع: $($case.State))" }
    elseif ($state -cne $case.State) { $note = '<< تحسّن، حدّث الفهرس' }
    Write-Host ("  {0,-6} {1} {2} {3}" -f $state, (Split-Path -Leaf $path), $detail, $note)
}
foreach ($group in $groups) { Write-Host "$($group): مطابق $($match[$group]) من $($total[$group])" }
Write-Host "سقط: $failed، ناقص: $($missing.Count)"
if ($failed -or $missing.Count) { exit 1 }
exit 0
