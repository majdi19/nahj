# بناء مِداد كاملًا (PowerShell 5.1): المفسّر الأصلي (بلا بايثون) + مكوّن بايثون الاختياري + WASM + الواجهة + Tauri، ثم نسخها إلى مجلد nahj بمجلد المستخدم (%USERPROFILE%\nahj).
# الاستعمال:  powershell -ExecutionPolicy Bypass -File editor\build.ps1 [-NoCopy] [-SkipRust] [-Dest folder]
#   -NoCopy   لا تنسخ لمجلد nahj (للتجريب)
#   -SkipRust لا تعيد بناء lang0/WASM (فقط الواجهة وTauri)
#   -Dest     وجهة النسخ بدل مجلد nahj (لفحص خطوة النسخ بمجلد مؤقت)
param([switch]$NoCopy, [switch]$SkipRust, [string]$Dest = (Join-Path $env:USERPROFILE 'nahj'))
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$editor = $PSScriptRoot
$repo   = Split-Path -Parent $editor
$lang0  = Join-Path $repo 'lang0'

# مجلد بناء قصير بحروف ASCII (مسارات المشروع فيها عربي وبعض الأدوات تتعثر فيها)
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = (Join-Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) 'target') }  # أو المجلد اللي حدده المستدعي
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '3' }  # أو القيمة التي حددها المستدعي (الحد الحالي على الجهاز: 2)
New-Item -ItemType Directory -Force -Path $(if ($env:NAHJ_BUILD_ROOT) { $env:NAHJ_BUILD_ROOT } else { 'build' }) | Out-Null
$target = $env:CARGO_TARGET_DIR

# يشغّل أمرًا بمهلة (دقائق) ويرمي خطأ إن فشل
function Invoke-Step([string]$Title, [string]$Dir, [string]$Exe, [string[]]$ArgList, [int]$Minutes = 30) {
    Write-Host "== $Title" -ForegroundColor Cyan
    if ($env:NAHJ_STEP_MINUTES) { $Minutes = [Math]::Min($Minutes, [int]$env:NAHJ_STEP_MINUTES) }
    $p = Start-Process -FilePath $Exe -ArgumentList $ArgList -WorkingDirectory $Dir -NoNewWindow -PassThru
    $null = $p.Handle  # يضمن ظهور ExitCode بعد الانتظار
    if (-not $p.WaitForExit($Minutes * 60 * 1000)) { try { $p.Kill() } catch {}; throw "مهلة: $Title" }
    $p.WaitForExit()
    if ($p.ExitCode -ne 0) { throw "فشل ($($p.ExitCode)): $Title" }
}

if (-not $SkipRust) {
    # 1) المفسّر الأصلي lang0.exe: كل الأدوات وبلا بايثون (ما بيستورد python*.dll ويشتغل على جهاز ما فيه بايثون)
    Invoke-Step 'lang0 (tools) release' $lang0 'cargo' @('build', '--release', '--features', 'tools', '--bin', 'lang0')
    # 1ب) مكوّن بايثون الاختياري lang0-python.exe: نفس الأمر بالجسر. lang0.exe بيسلّمه البرنامج لما بيستعمل الجسر وهو جنبه
    Invoke-Step 'lang0-python (python,tools) release' $lang0 'cargo' @('build', '--release', '--config', 'profile.release.panic=\"unwind\"', '--features', 'python,tools', '--bin', 'lang0-python')
    # 2) WASM للمتصفح: النواة (lang0.wasm) + وحدة الأدوات الكسولة (lang0-tools.wasm)
    $wasmOut = Join-Path $target 'wasm32-unknown-unknown\release\lang0.wasm'
    # ولا مسار محلي (وفيه اسم المستخدم) جوّا ملفات wasm: scripts\wasm_flags.py
    $oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
    $env:CARGO_ENCODED_RUSTFLAGS = (& python (Join-Path $repo 'scripts\wasm_flags.py'))
    if ($LASTEXITCODE -ne 0 -or -not $env:CARGO_ENCODED_RUSTFLAGS) { throw 'scripts\wasm_flags.py فشل' }
    Invoke-Step 'lang0 wasm (core)' $lang0 'cargo' @('rustc', '--release', '--lib', '--crate-type', 'cdylib', '--target', 'wasm32-unknown-unknown', '--', '-C', 'opt-level=z', '-C', 'link-arg=-zstack-size=16777216')
    Copy-Item $wasmOut (Join-Path $repo 'web\lang0.wasm') -Force
    Invoke-Step 'lang0 wasm (tools)' $lang0 'cargo' @('rustc', '--release', '--lib', '--crate-type', 'cdylib', '--target', 'wasm32-unknown-unknown', '--features', 'wasm-tools', '--', '-C', 'opt-level=z', '-C', 'link-arg=-zstack-size=16777216')
    Copy-Item $wasmOut (Join-Path $repo 'web\lang0-tools.wasm') -Force
    Invoke-Step 'lang0 wasm (publish)' $lang0 'cargo' @('rustc', '--release', '--lib', '--crate-type', 'cdylib', '--target', 'wasm32-unknown-unknown', '--features', 'packs,lawha', '--', '-C', 'opt-level=z', '-C', 'link-arg=-zstack-size=16777216')
    Copy-Item $wasmOut (Join-Path $repo 'web\lang0-publish.wasm') -Force
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}

# 3) الواجهة (esbuild)
if (-not (Test-Path (Join-Path $editor 'node_modules'))) { Invoke-Step 'npm install' $editor 'cmd.exe' @('/c', 'npm', 'install') 10 }
Invoke-Step 'editor dist' $editor 'node' @('scripts\build.mjs') 5

# 4) Tauri (إصدار بدون حزمة)
Invoke-Step 'tauri release' $editor 'cmd.exe' @('/c', 'npx', 'tauri', 'build', '--no-bundle') 40
$exe = Join-Path $target 'release\midad.exe'
$eng = Join-Path $target 'release\lang0.exe'
$pyc = Join-Path $target 'release\lang0-python.exe'
# اسم المنتج بمورد إصدار المحرر = اسم باقي الملفات («نهج (nahj)» من config.rs)؛ «مِداد» يضل وصف الملف (tauri-build بيحطه اسم منتج ووصفًا معًا)
& python -X utf8 (Join-Path $editor 'scripts\stamp-version.py') $exe
if ($LASTEXITCODE -ne 0) { throw 'فشل توحيد اسم المنتج بمورد إصدار المحرر' }
# لا يصلح بناء خاص مصدرًا للحزم العامة. تربط البصمة التحقق بالملف التنفيذي نفسه.
$profile = if ($env:NAHJ_PRIVATE_LESSONS -eq '1') { 'private' } else { 'public' }
$record = $profile + ' ' + (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
[IO.File]::WriteAllText($exe + '.profile', $record)
if (-not (Test-Path $exe)) { throw "ما لقيت $exe" }
if (-not (Test-Path $eng)) { throw "ما لقيت $eng" }
if (-not (Test-Path $pyc)) { throw "ما لقيت $pyc" }
Write-Host ("midad.exe {0:N1} MB, lang0.exe {1:N1} MB, lang0-python.exe {2:N1} MB (اختياري)" -f ((Get-Item $exe).Length / 1MB), ((Get-Item $eng).Length / 1MB), ((Get-Item $pyc).Length / 1MB))

if ($NoCopy) { Write-Host 'تخطّيت النسخ (-NoCopy)'; return }

# 5) نسخ لمجلد nahj: نغلق نسخة المحرر الشغّالة من نفس المجلد بس (هي اللي قافلة الملف) ثم ننسخ البرامج والحزم والرخص
$running = @(Get-Process -Name 'midad' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $Dest 'midad.exe') })
if ($running.Count) { $running | Stop-Process -Force; Start-Sleep -Milliseconds 800 }
. (Join-Path $editor 'dist-files.ps1')
Copy-NahjFiles $repo (Join-Path $target 'release') $Dest
Copy-NahjZ3 $repo $Dest
& python (Join-Path $repo 'scripts\notices.py') --check *> $null
if ($LASTEXITCODE -ne 0) { Write-Host 'تنبيه: THIRD-PARTY-NOTICES.txt مش محدّث للتبعيات الحالية: شغّل python scripts\notices.py قبل التوزيع' -ForegroundColor Yellow }
Write-Host "✓ نسخة جديدة بـ $Dest" -ForegroundColor Green
