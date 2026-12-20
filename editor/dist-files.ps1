# الملفات اللي بتنشحن مع المحرر. مشتركة بين build.ps1 (نسخة مجلد nahj) وdist.ps1 (zip التوزيع). تُستدعى بـ«. dist-files.ps1».
# بتكتب فوق ملفاتنا بس، وما بتمحي إشي بالوجهة (حزم المستخدم جوّا «حزم» بتضل).
# الحزم: `استخدم اسم` بيدوّر على مجلد «حزم» جنب lang0.exe. مجلدات «فحص» (سكربتات بايثون للمطوّر) ما بتنشحن.
# مفصولة بدالة لأنه make_release.ps1 بيستعملها هي كمان.
function Copy-NahjPacks([string]$Repo, [string]$Dest) {
    $packs = Join-Path $Dest 'حزم'
    New-Item -ItemType Directory -Force -Path $packs | Out-Null
    Copy-Item -LiteralPath (Join-Path $Repo 'حزم\فهرس.txt') -Destination $packs -Force
    foreach ($p in Get-ChildItem -LiteralPath (Join-Path $Repo 'حزم') -Directory) {
        if (-not (Test-Path -LiteralPath (Join-Path $p.FullName "$($p.Name).nahj"))) { throw "حزمة بلا ملف: $($p.Name)" }
        $to = Join-Path $packs $p.Name
        New-Item -ItemType Directory -Force -Path $to | Out-Null
        foreach ($f in 'بيان.txt', "$($p.Name).nahj", 'مثال.nahj', 'مثال.out') {
            $from = Join-Path $p.FullName $f
            if (Test-Path -LiteralPath $from) { Copy-Item -LiteralPath $from -Destination $to -Force }
        }
    }
}

function Copy-NahjFiles([string]$Repo, [string]$Release, [string]$Dest, [string]$EditorName = 'midad.exe') {
    New-Item -ItemType Directory -Force -Path $Dest | Out-Null
    # البرامج: المحرر + المفسّر + مكوّن بايثون الاختياري (جنب بعض، المحرر بيدوّر على المفسّر بمجلده)
    Copy-Item -LiteralPath (Join-Path $Release 'midad.exe') -Destination (Join-Path $Dest $EditorName) -Force   # التوزيع: midad.exe
    Copy-Item -LiteralPath (Join-Path $Release 'lang0.exe') -Destination $Dest -Force
    # مكوّن بايثون مع بايثون تبعه بمجلد «python»: «استخدم» لمكتبات بايثون بتشتغل بدون ما المستخدم يثبّت إشي
    $py = Join-Path $Dest 'python'
    & python (Join-Path $Repo 'editor\scripts\python-runtime.py') $py
    if ($LASTEXITCODE -ne 0) { throw 'ما قدرت أجهّز مجلد python (بده بايثون 3.14 كامل على جهاز البناء)' }
    Copy-Item -LiteralPath (Join-Path $Release 'lang0-python.exe') -Destination $py -Force
    Copy-NahjPacks $Repo $Dest
    # الرخصة والإشعارات بتنشحن مع كل نسخة (MIT وBSD وApache والخطوط وWebView2 بيشترطوا نصوصهم مع الملف الثنائي)
    # رخصة نهج: MIT OR Apache-2.0، على اختيار المستعمل
    Copy-Item -LiteralPath (Join-Path $Repo 'LICENSE-MIT') -Destination (Join-Path $Dest 'LICENSE-MIT.txt') -Force
    Copy-Item -LiteralPath (Join-Path $Repo 'LICENSE-APACHE') -Destination (Join-Path $Dest 'LICENSE-APACHE.txt') -Force
    Copy-Item -LiteralPath (Join-Path $Repo 'THIRD-PARTY-NOTICES.txt') -Destination (Join-Path $Dest 'THIRD-PARTY-NOTICES.txt') -Force
}

# Z3 للبرهان («lang0 تحقق»): بنسخة مجلد nahj وبـzip التوزيع. -Required (التوزيع): نقص z3 أو مكتبة أو الرخصة بيوقّف البناء. المصدر: NAHJ_Z3، أو .z3-venv بالمستودع
# أو بنسخة العمل spike-verify (من وين بتستعمله اختبارات التطوير). بيروح لمجلد «z3» جنب lang0.exe مع مكتبات C++ تبعته.
function Copy-NahjZ3([string]$Repo, [string]$Dest, [switch]$Required) {
    $roots = @($Repo)
    $up = Split-Path -Parent $Repo
    if ((Split-Path -Leaf $up) -eq '.worktrees') { $roots += Split-Path -Parent $up }
    $candidates = @($env:NAHJ_Z3, $env:NOON_Z3)
    foreach ($r in $roots) {
        foreach ($v in '.z3-venv', '.worktrees\spike-verify\.z3-venv') {
            foreach ($sub in 'Scripts', 'bin') { $candidates += Join-Path $r "$v\$sub\z3.exe" }
        }
    }
    $z3 = $candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    if (-not $z3 -and $Required) { throw 'ما لقيت z3.exe: التوزيع لازم يشحنه (حط NAHJ_Z3 وأعد البناء)' }
    if (-not $z3) { Write-Host 'تنبيه: ما لقيت z3.exe، فالنسخة بلا برهان (حط NAHJ_Z3 وأعد البناء)' -ForegroundColor Yellow; return }
    $to = Join-Path $Dest 'z3'
    New-Item -ItemType Directory -Force -Path $to | Out-Null
    Copy-Item -LiteralPath $z3 -Destination (Join-Path $to 'z3.exe') -Force
    $from = Split-Path -Parent $z3
    $wheel = Join-Path (Split-Path -Parent $from) 'Lib\site-packages\z3\lib'
    foreach ($dll in 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll') {
        $src = @((Join-Path $from $dll), (Join-Path $wheel $dll)) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
        if ($src) { Copy-Item -LiteralPath $src -Destination $to -Force }
        elseif ($Required) { throw "$dll مش موجود جنب z3: التوزيع لازم يشحنه" }
        else { Write-Host "تنبيه: $dll مش موجود جنب z3، فـz3 بيعتمد على نسخة النظام" -ForegroundColor Yellow }
    }
    # الرخصة (MIT): نصها بينحط بـ scripts\notices-extra من المصدر الرسمي. ما منكتبه من الذاكرة
    $licence = Join-Path $Repo 'scripts\notices-extra\z3-LICENSE.txt'
    if (Test-Path -LiteralPath $licence) { Copy-Item -LiteralPath $licence -Destination (Join-Path $to 'LICENSE.txt') -Force }
    elseif ($Required) { throw 'نص رخصة Z3 ناقص (scripts\notices-extra\z3-LICENSE.txt): ما بينوزّع z3 بلاها' }
    else {
        $note = @('Z3 Theorem Prover (z3.exe) | MIT | https://github.com/Z3Prover/z3',
            'نص الرخصة الكامل مش موجود على جهاز البناء. لا توزّع هالمجلد قبل ما ينضاف (scripts\notices-extra\z3-LICENSE.txt).')
        [IO.File]::WriteAllLines((Join-Path $to 'اقرأني.txt'), $note, (New-Object Text.UTF8Encoding($true)))
        Write-Host 'تنبيه: نص رخصة Z3 ناقص (scripts\notices-extra\z3-LICENSE.txt): للاستعمال الشخصي بس، لا توزّع' -ForegroundColor Yellow
    }
    # بيشتغل من مكانه بـPATH ما فيه إلا ويندوز؟
    $old = $env:PATH
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    try { $version = & (Join-Path $to 'z3.exe') --version; $code = $LASTEXITCODE } finally { $env:PATH = $old }
    if ($code -ne 0) { throw "z3.exe المنسوخ ما بيشتغل (رمز $code)" }
    Write-Host "z3 للبرهان: $version"
}
