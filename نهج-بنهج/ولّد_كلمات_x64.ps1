# بيولّد «كلمات_x64.nahj» من جدول اللغة «lang0\كلمات.txt»، حتى تغيير كلمة بالجدول يوصل لمترجم x64. بلا بايثون.
#   powershell -NoProfile -ExecutionPolicy Bypass -File ولّد_كلمات_x64.ps1 [-Table جدول] [-Check]
#   كود المترجم مكتوب بكلمات «كلمات_x64_الأساس.txt». كل كتابة بالجدول مش موجودة بالأساس بتتحوّل (وقت ترجمة برنامج المستخدم)
#   للكلمة اللي بالأساس لنفس المعرّف. جدول بلا ولا كتابة جديدة: دالتين بيرجّعوا الكلمة متل ما هي.
#   -Check: ما بيكتب إشي، ورمز الخروج 1 إذا الملف المولّد قديم. «ابنِ_x64.ps1» بيشغّله لحاله قبل البناء.
# خانة «مسرودة» (7) مش مدعومة بنسخة x64 وما بتنقرا.
param([string]$Table = '', [switch]$Check)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
$utf8 = New-Object Text.UTF8Encoding $false
$here = $PSScriptRoot
if (-not $Table) { $Table = Join-Path (Split-Path -Parent $here) 'lang0\كلمات.txt' }
$Table = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Table)
$base = Join-Path $here 'كلمات_x64_الأساس.txt'
$out = Join-Path $here 'كلمات_x64.nahj'

function Plain($w) { $w -creplace '[ً-ْـ]', '' }
function Fold($w) { (Plain $w) -creplace '[أإآ]', [string][char]0x0627 -creplace [string][char]0x0649, [string][char]0x064A -creplace [string][char]0x0629, [string][char]0x0647 }
function Fail($why) { [Console]::Error.WriteLine("كلمات x64: $why"); exit 1 }

# المعرّف -> { word, spellings (الكلمة، المقبولة، القديمة)، forms (المطابقة)، start (أول السطر) } كلها بلا تشكيل
function Read-Table($path) {
    $rows = [ordered]@{}
    foreach ($line in [IO.File]::ReadAllLines($path, $utf8)) {
        $line = $line.Trim([char]0xFEFF, ' ', "`t")
        if (-not $line -or $line.StartsWith('#')) { continue }
        $c = @($line.Split('|') | ForEach-Object { $_.Trim() })
        $col = { param($k) if ($k -lt $c.Count) { @($c[$k] -split '\s+' | Where-Object { $_ }) } else { @() } }
        if ($c.Count -lt 2 -or -not $c[0] -or -not $c[1]) { Fail "سطر غلط بـ$path : $line" }
        $spell = @(@(& $col 1) + @(& $col 2) + @(& $col 3) | ForEach-Object { Plain $_ })
        $forms = @(@(& $col 4) | ForEach-Object { Plain $_ })
        $start = @(@(& $col 5) | ForEach-Object { Plain ($_.Split('=')[0]) })
        foreach ($w in $spell + $forms + $start) {
            if ($w -cnotmatch '^[ء-غف-ي_][ء-غف-ي_0-9]*$') { Fail "«$w» مش كلمة عربية ($($c[0]))" }
        }
        $rows[$c[0]] = @{ Word = (Plain $c[1]); Spell = $spell; Forms = $forms; Start = $start }
    }
    return $rows
}

$old = Read-Table $base
$new = Read-Table $Table

# كل كتابة بالأساس، لأي كلمة (أي سطر)
$known = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::Ordinal)
foreach ($r in $old.Values) { foreach ($w in $r.Spell + $r.Forms + $r.Start) { [void]$known.Add($w) } }

$exact = New-Object 'Collections.Specialized.OrderedDictionary' ([StringComparer]::Ordinal)   # كلمات محجوزة وأخواتها: مطابقة حرفية
$folded = New-Object 'Collections.Specialized.OrderedDictionary' ([StringComparer]::Ordinal)  # أسماء مبنية: متل المحرك بلا فرق همزات

function Add-Word($id, $from, $to) {
    $o = $old[$id]
    if (($o.Spell + $o.Forms + $o.Start) -ccontains $from) { return }
    if ($known.Contains($from)) {
        # سطرين بكلمة وحدة عن قصد (اطبع، قائمة...): ما في إشي نغيّره إذا الأساس بيعرفها لسطر إله نفس الكلمة
        foreach ($other in $old.Values) { if ((($other.Spell + $other.Forms + $other.Start) -ccontains $from) -and $other.Word -ceq $o.Word) { return } }
        Fail "«$from» ($id) إلها معنى تاني جوّا مترجم x64، ما بتنفع كلمة جديدة"
    }
    $family = $id.Split('.')[0]
    $map = $exact
    $key = $from
    if (@('fn', 'lib', 'mod') -ccontains $family) { $map = $folded; $key = Fold $from }
    if ($map.Contains($key) -and $map[$key] -cne $to) { Fail "«$from» مكتوبة لكلمتين مختلفتين ($($map[$key]) و$to)" }
    $map[$key] = $to
}

foreach ($id in $new.Keys) {
    if (-not $old.Contains($id)) {
        Write-Host "تنبيه: المعرّف $id جديد بالجدول ومترجم x64 ما بيعرفه (بده كود وسطر بـ«كلمات_x64_الأساس.txt»)"
        continue
    }
    $r = $new[$id]
    $o = $old[$id]
    foreach ($w in $r.Spell) { Add-Word $id $w $o.Word }
    # المطابقة: متل المطابقة اللي بنفس الترتيب بالأساس، وإلا الكلمة نفسها
    for ($i = 0; $i -lt $r.Forms.Count; $i++) {
        $to = $o.Word
        if ($i -lt $o.Forms.Count) { $to = $o.Forms[$i] }
        Add-Word $id $r.Forms[$i] $to
    }
    # أول السطر («وليكن»): لكلمة بالأساس بتبدأ بنفس الحرف
    foreach ($w in $r.Start) {
        $same = @($o.Start | Where-Object { $_[0] -ceq $w[0] })
        if ($same.Count) { Add-Word $id $w $same[0] }
        elseif (-not (($o.Spell + $o.Forms + $o.Start) -ccontains $w)) { Fail "«$w» ($id): ما في كلمة أول سطر بالأساس بتبدأ بنفس الحرف" }
    }
    foreach ($w in $o.Spell + $o.Forms + $o.Start) {
        if (-not (($r.Spell + $r.Forms + $r.Start) -ccontains $w)) { Write-Host "تنبيه: «$w» ($id) انشالت من الجدول، ومترجم x64 لسا بيقبلها" }
    }
}

$lines = New-Object Collections.Generic.List[string]
$lines.Add('-- مولّد بـ«ولّد_كلمات_x64.ps1» من lang0/كلمات.txt. لا تعدّله بإيدك.')
$lines.Add('-- الكلمة اللي كتبها المستخدم -> الكلمة اللي بيعرفها كود المترجم («كلمات_x64_الأساس.txt»).')
$changed = $exact.Count + $folded.Count
$lines.Add('')
$lines.Add('عرّف كلمة_داخلية ك')
foreach ($key in $exact.Keys) { $lines.Add("    إذا ك == `"$key`" فأرجع `"$($exact[$key])`"") }
if ($folded.Count) {
    $lines.Add('    ليكن مطوي = طيّ ك')
    foreach ($key in $folded.Keys) { $lines.Add("    إذا مطوي == `"$key`" فأرجع `"$($folded[$key])`"") }
}
$lines.Add('    أرجع ك')
$lines.Add('')
$lines.Add('-- المشخّص بيشوف الكلمة بتشكيلها')
$lines.Add('عرّف كلمة_بالتشخيص ك')
if ($changed) {
    $lines.Add('    ليكن مجردة = وحّد ك مع قائمة_الحركات')
    $lines.Add('    ليكن داخلية_ = كلمة_داخلية مجردة')
    $lines.Add('    إذا داخلية_ != مجردة فأرجع داخلية_')
}
$lines.Add('    أرجع ك')
$text = ($lines -join "`n") + "`n"

$have = ''
if (Test-Path -LiteralPath $out) { $have = [IO.File]::ReadAllText($out, $utf8).Replace("`r`n", "`n") }
if ($have -ceq $text) { Write-Host "كلمات x64: الملف المولّد مطابق للجدول ($changed كلمة جديدة)"; exit 0 }
if ($Check) { Fail "«كلمات_x64.nahj» أقدم من الجدول. ابنِ بـ«ابنِ_x64.ps1 -UpdateSeed»" }
[IO.File]::WriteAllText($out, $text, $utf8)
Write-Host "كلمات x64: انكتب «كلمات_x64.nahj» ($changed كلمة جديدة)"
exit 0
