# Drives the REAL Windows file dialog that belongs to a given process (UI Automation + a real mouse click on its button).
# Used by dialog-e2e.mjs. ASCII only on purpose.   -ProcId <pid> -File <full path> [-Shot <png>]   prints a JSON line.
param([int]$ProcId, [string]$File, [string]$Shot = '')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class M { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
  public static void Click() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(80); mouse_event(4, 0, 0, 0, UIntPtr.Zero); } }
'@
[void][M]::SetProcessDPIAware()  # physical pixels: UIA rectangles, CopyFromScreen and the mouse then agree
$AE = [System.Windows.Automation.AutomationElement]
$root = $AE::RootElement
$dlg = $null
for ($i = 0; $i -lt 100 -and -not $dlg; $i++) {
    $cond = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $ProcId)
    foreach ($w in $root.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)) {
        if ($w.Current.ClassName -eq '#32770') { $dlg = $w; break }
    }
    if (-not $dlg) { Start-Sleep -Milliseconds 100 }
}
if (-not $dlg) { Write-Output '{"ok":false,"error":"no dialog"}'; exit 1 }
Start-Sleep -Milliseconds 700
# the dialog opens behind the window that has the focus (Windows' focus-stealing rule): bring it to the front (an Alt tap allows SetForegroundWindow)
$h = [IntPtr]$dlg.Current.NativeWindowHandle
[M]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [M]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
[void][M]::ShowWindow($h, 9); [void][M]::SetForegroundWindow($h); Start-Sleep -Milliseconds 500
$title = $dlg.Current.Name
function Find-ById($el, $id) { $c = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $id); return $el.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c) }
# the file-type combo: read what the filter says
$types = $null; foreach ($id in '1136', 'cmb1') { $t = Find-ById $dlg $id; if ($t) { $types = $t; break } }
$filter = ''
if ($types) { $filter = $types.Current.Name }
if (-not $filter) { foreach ($e in $dlg.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.Name -match '\(\*\.') { $filter = $e.Current.Name; break } } }
$c1148 = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, '1148')
$edit = $null
foreach ($id in '1148', '1001') {
    $cid = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $id)
    foreach ($e in $dlg.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cid)) { if ($e.Current.ClassName -eq 'Edit') { $edit = $e; break } }
    if ($edit) { break }
}
if (-not $edit) {
    $dump = foreach ($e in $dlg.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { if ($e.Current.AutomationId -like 'System.*' -or $e.Current.ControlType.ProgrammaticName -match 'ListItem|Text$|Image') { continue }; '{0}|{1}|{2}|{3}' -f $e.Current.ControlType.ProgrammaticName, $e.Current.AutomationId, $e.Current.ClassName, $e.Current.Name }
    Write-Output (@{ ok = $false; error = 'no file name edit'; title = $title; tree = @($dump) } | ConvertTo-Json -Compress); exit 1
}
[void][M]::SendMessage([IntPtr]$edit.Current.NativeWindowHandle, 0x000C, [IntPtr]::Zero, $File)
Start-Sleep -Milliseconds 300
if ($Shot) {
    $r = $dlg.Current.BoundingRectangle
    $bmp = New-Object System.Drawing.Bitmap ([int]$r.Width), ([int]$r.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $bmp.Size); $bmp.Save($Shot); $g.Dispose(); $bmp.Dispose()
}
$c1 = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, '1')
$btn = $null
foreach ($e in $dlg.FindAll([System.Windows.Automation.TreeScope]::Descendants, $c1)) { if ($e.Current.ClassName -eq 'Button') { $btn = $e; break } }
$br = $btn.Current.BoundingRectangle
$px = [int]($br.X + $br.Width / 2); $py = [int]($br.Y + $br.Height / 2)
# safety: click only if the element under the pointer belongs to the app's own process (never another window)
$under = $AE::FromPoint((New-Object System.Windows.Point($px, $py)))
if ($under.Current.ProcessId -ne $ProcId) { Write-Output '{"ok":false,"error":"the button is not under the pointer position (not clicking)"}'; exit 1 }
[M]::SetCursorPos($px, $py); Start-Sleep -Milliseconds 200; [M]::Click()
Write-Output ('{"ok":true,"title":"' + $title.Replace('"', "'") + '","filter":"' + ([string]$filter).Replace('"', "'") + '","button":"' + $btn.Current.Name + '"}')
