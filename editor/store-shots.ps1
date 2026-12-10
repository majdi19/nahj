# لقطات المتجر الثمانية بأمر واحد، وولا نافذة على شاشة المستخدم:
#   powershell -ExecutionPolicy Bypass -File editor\store-shots.ps1 -Build C:\...\nahj-0.1.1 -Out C:\...\shots
#   -Build  مجلد توزيع مبني (فيه midad.exe ومعه z3)، من نفس الـcommit اللي انشغّل منه السكربت
#   -Out    مجلد اللقطات
# 1-4 و6-8 من نسخة الويب (بتنبني هون: editor\scripts\build.mjs) بكروم headless. 5 «تحقّق» من تطبيق -Build على سطح مكتب مخفي
# (CreateDesktop + lpDesktop) ببيانات تطبيق وWebView2 معزولة من أول تشغيل. نسخة الويب بتستعمل web\lang0*.wasm المودعين.
param([Parameter(Mandatory)][string]$Build, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$editor = $PSScriptRoot
$app = Join-Path $Build 'midad.exe'
if (-not (Test-Path -LiteralPath $app)) { throw "ما في midad.exe بـ $Build (شغّل editor\dist.ps1)" }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path -LiteralPath $Out).Path
$bad = 0

Push-Location $editor
try {
    & node scripts\build.mjs | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'ما انبنت نسخة الويب (node scripts\build.mjs)' }
    & node scripts\store-shots.mjs web $Out
    if ($LASTEXITCODE -ne 0) { $bad++ }
} finally { Pop-Location }

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Desk {
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
  public static extern IntPtr CreateDesktopW(string name, IntPtr dev, IntPtr mode, uint flags, uint access, IntPtr sa);
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct SI { public int cb; public string r; public string desk; public string title; public int x, y, w, h, xc, yc, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] public struct PI { public IntPtr hp, ht; public int pid, tid; }
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
  public static extern bool CreateProcessW(string app, System.Text.StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string dir, ref SI si, out PI pi);
  [DllImport("kernel32.dll")] public static extern uint WaitForSingleObject(IntPtr h, uint ms);
  [DllImport("kernel32.dll")] public static extern bool GetExitCodeProcess(IntPtr h, out uint c);
  [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
  public const string NAME = "nahj-store-shots";
  public static IntPtr Make() { return CreateDesktopW(NAME, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000 /*GENERIC_ALL*/, IntPtr.Zero); }
  public static PI Start(string cmd, string dir) {
    var si = new SI(); si.cb = Marshal.SizeOf(si); si.desk = "WinSta0\\" + NAME;
    PI pi; if (!CreateProcessW(null, new System.Text.StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, false, 0x08000000 /*CREATE_NO_WINDOW*/, IntPtr.Zero, dir, ref si, out pi))
      throw new Exception("CreateProcess failed " + Marshal.GetLastWin32Error());
    return pi;
  }
}
'@
$run = Join-Path ([IO.Path]::GetTempPath()) ('nahj-store-shots-' + [Guid]::NewGuid().ToString('N'))
foreach ($d in "$run\Roaming", "$run\Local", "$run\webview2") { New-Item -ItemType Directory -Force -Path $d | Out-Null }
$desktop = [Desk]::Make()
if ($desktop -eq [IntPtr]::Zero) { throw 'CreateDesktop failed' }
$saved = @{}
foreach ($k in 'APPDATA', 'LOCALAPPDATA', 'WEBVIEW2_USER_DATA_FOLDER', 'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', 'NAHJ_PUBLISH_NO_OPEN', 'NAHJ_Z3') { $saved[$k] = [Environment]::GetEnvironmentVariable($k) }
$started = $null
try {
    $env:APPDATA = "$run\Roaming"; $env:LOCALAPPDATA = "$run\Local"; $env:WEBVIEW2_USER_DATA_FOLDER = "$run\webview2"
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=0 --remote-allow-origins=*'   # منفذ حر: WebView2 بيكتبه بمجلد بياناته المعزول
    $env:NAHJ_PUBLISH_NO_OPEN = '1'
    $env:NAHJ_Z3 = $null   # z3 اللي جنب التطبيق
    $started = [Desk]::Start('"' + $app + '"', $Build)
    $portFile = "$run\webview2\EBWebView\DevToolsActivePort"
    $port = 0
    for ($i = 0; $i -lt 300 -and -not $port; $i++) {
        Start-Sleep -Milliseconds 100
        try { $port = [int](Get-Content -LiteralPath $portFile -TotalCount 1 -ErrorAction Stop) } catch { }   # لسا ما انكتب
    }
    if (-not $port) { Write-Host "FAIL  التطبيق ما كتب منفذ التصحيح: $portFile"; $bad++ }
    else {
        Start-Sleep -Seconds 2
        & node (Join-Path $editor 'scripts\store-shots.mjs') desktop $Out $port
        if ($LASTEXITCODE -ne 0) { $bad++ }
    }
} finally {
    if ($started) { & taskkill /PID $started.pid /T /F | Out-Null; [void][Desk]::CloseHandle($started.hp) }
    foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) }
    Start-Sleep -Seconds 2
    $left = @(Get-CimInstance Win32_Process | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -like "*$run*" })
    if ($left.Count) { Write-Host "FAIL  عمليات باقية: $($left.ProcessId -join ' ')"; $bad++ }
    elseif ($run -like '*nahj-store-shots-*') { Remove-Item -LiteralPath $run -Recurse -Force -ErrorAction SilentlyContinue }
}
$count = @(Get-ChildItem -LiteralPath $Out -Filter '*.png').Count
Write-Host "اللقطات: $count بـ $Out"
if ($bad) { exit 1 }
