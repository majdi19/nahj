# Helper of x64-run-desktop.mjs (ASCII only). Works on the desktop of the calling process.
#   -Desktop                 print the name of the current desktop
#   -ProcId n                print "hwnd" of each visible top-level window of process n
#   -ProcId n -Shot f.png    save the first window as a picture (PrintWindow)
#   -ProcId n -Close         post WM_CLOSE to its windows
#   -ProcId n -Key vk        post a key press to its first window
param([switch]$Desktop, [int]$ProcId, [string]$Shot, [switch]$Close, [int]$Key)
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetThreadDesktop(uint tid);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool GetUserObjectInformationW(IntPtr h, int i, StringBuilder b, int len, out int need);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  public static string DesktopName() { var b = new StringBuilder(256); int n; GetUserObjectInformationW(GetThreadDesktop(GetCurrentThreadId()), 2, b, 512, out n); return b.ToString(); }
  public static List<IntPtr> Windows(uint pid) {
    var list = new List<IntPtr>();
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) { RECT r; GetWindowRect(h, out r); if (r.r - r.l > 50 && r.b - r.t > 50) list.Add(h); } return true; }, IntPtr.Zero);
    return list;
  }
}
'@
if ($Desktop) { [W]::DesktopName(); return }
$wins = [W]::Windows([uint32]$ProcId)
if ($Close) { foreach ($h in $wins) { [void][W]::PostMessageW($h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }; return }
if ($Key -and $wins.Count) { [void][W]::PostMessageW($wins[0], 0x100, [IntPtr]$Key, [IntPtr]1); Start-Sleep -Milliseconds 80; [void][W]::PostMessageW($wins[0], 0x101, [IntPtr]$Key, [IntPtr]0xC0000001L); return }
if ($Shot -and $wins.Count) {
  Add-Type -AssemblyName System.Drawing
  $r = New-Object W+RECT; [void][W]::GetWindowRect($wins[0], [ref]$r)
  $bmp = New-Object System.Drawing.Bitmap ($r.r - $r.l), ($r.b - $r.t)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc()
  [void][W]::PrintWindow($wins[0], $dc, 2); $g.ReleaseHdc($dc)
  $bmp.Save($Shot, [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()
}
foreach ($h in $wins) { "$h" }
