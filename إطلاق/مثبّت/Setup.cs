// مثبّت نهج: خطوة وحدة، لكل مستخدم (HKCU)، بلا صلاحيات مدير.
// يُترجم بـcsc تبع .NET Framework 4 الموجود بكل ويندوز 10/11 (ابنِ_المثبّت.ps1).
// نفس الملف بيطلع ملفين: المثبّت (فيه الحزمة payload.zip كمورد) والمزيل (بلا حزمة، /define:UNINSTALLER).
//
// الخيارات:
//   /quiet           بلا أي نافذة (للفحص وللتثبيت الصامت)
//   /dir=PATH        مجلد التثبيت (الافتراضي %LOCALAPPDATA%\Programs\Nahj)
//   /regroot=KEY     جذر بديل تحت HKCU للفحص (مثلاً Software\NahjInstallTest)؛ الافتراضي Software
//   /shortcutdir=PATH  حط الاختصارين بهالمجلد بدل سطح المكتب وقائمة ابدأ (للفحص)
//   /uninstall       إزالة (المزيل بيشتغل هيك افتراضيًا)
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Windows.Forms;
using Microsoft.Win32;

// عنوان الملف واسم المنتج والإصدار (مورد الإصدار) بتجي من AssemblyInfo.cs اللي بيولّده ابنِ_المثبّت.ps1: اسم المنتج من lang0\src\config.rs متل باقي الملفات، والإصدار من -Version

static class Setup
{
    const string AppKey = "Nahj";
    const string ProgId = "Nahj.Source";
    static readonly string[] Extensions = { ".nahj", ".نهج", ".noon" };
    const string DisplayName = "نهج (لغة البرمجة العربية) ومحرر مِداد";

    static bool quiet;
    static string shortcutDir;
    static string regRoot = "Software";
    static string logPath;

    [STAThread]
    static int Main(string[] args)
    {
        string dir = null;
        bool uninstall = false;
#if UNINSTALLER
        uninstall = true;
#endif
        foreach (var a in args)
        {
            string l = a.ToLowerInvariant();
            if (l == "/quiet" || l == "/s") quiet = true;
            else if (l == "/uninstall") uninstall = true;
            else if (l.StartsWith("/shortcutdir=")) shortcutDir = a.Substring(13).Trim('"');
            else if (l.StartsWith("/dir=")) dir = a.Substring(5).Trim('"');
            else if (l.StartsWith("/regroot=")) regRoot = a.Substring(9).Trim('"', '\\');
            else if (l.StartsWith("/log=")) logPath = a.Substring(5).Trim('"');
        }
        try
        {
            if (uninstall) return Uninstall(dir);
            return Install(dir);
        }
        catch (Exception e)
        {
            Log("ERROR " + e);
            Say("تعذّر التثبيت أو الإزالة:\n" + e.Message, true);
            return 1;
        }
    }

    // ---------- التثبيت ----------
    static int Install(string dir)
    {
        if (dir == null) dir = DefaultDir();
        dir = Path.GetFullPath(dir);
        if (!quiet)
        {
            var r = MessageBox.Show("رح نثبّت نهج ومحرر مِداد في:\n" + dir + "\n\nبلا صلاحيات مدير. نكمّل؟",
                "تثبيت نهج", MessageBoxButtons.OKCancel, MessageBoxIcon.Question,
                MessageBoxDefaultButton.Button1, MessageBoxOptions.RtlReading | MessageBoxOptions.RightAlign);
            if (r != DialogResult.OK) return 2;
        }
        Log("install to " + dir + " regroot=" + regRoot);

        // الحزمة: zip مضمّن كمورد
        string tmp = dir + ".new-" + Process.GetCurrentProcess().Id;
        if (Directory.Exists(tmp)) Directory.Delete(tmp, true);
        Directory.CreateDirectory(tmp);
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload.zip"))
        {
            if (s == null) throw new Exception("الحزمة مش موجودة داخل المثبّت");
            using (var z = new ZipArchive(s, ZipArchiveMode.Read))
                foreach (var e in z.Entries)
                {
                    string target = Path.GetFullPath(Path.Combine(tmp, e.FullName));
                    if (!target.StartsWith(tmp + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
                        throw new Exception("مسار غريب بالحزمة: " + e.FullName);
                    if (e.FullName.EndsWith("/")) { Directory.CreateDirectory(target); continue; }
                    Directory.CreateDirectory(Path.GetDirectoryName(target));
                    e.ExtractToFile(target, true);
                }
        }
        // نفحص مِداد قبل استبدال ملفات النسخة المثبتة أو تسجيل اختصاراتها.
        try { WebView2Prerequisite.Ensure(EditorPath(tmp), Log); }
        catch { TryDeleteDir(tmp); throw; }

        // المزيل الصغير بيجي مع الحزمة باسم uninstall.exe

        // ترقية بمكانها: القديم بينشال كامل (الملفات كلها منّا) والجديد بياخد مكانه
        if (Directory.Exists(dir))
        {
            string old = dir + ".old-" + Process.GetCurrentProcess().Id;
            try { Directory.Move(dir, old); }
            catch (IOException)
            {
                Directory.Delete(tmp, true);
                throw new Exception("في نسخة شغّالة من نهج أو مِداد. سكّرها وجرّب كمان مرة.");
            }
            Directory.Move(tmp, dir);
            TryDeleteDir(old);
        }
        else
        {
            Directory.CreateDirectory(Path.GetDirectoryName(dir));
            Directory.Move(tmp, dir);
        }

        string midad = EditorPath(dir);
        string binDir = Directory.Exists(Path.Combine(dir, "محرك")) ? Path.Combine(dir, "محرك") : dir;

        // ربط الملفات
        using (var cls = Hkcu().CreateSubKey(regRoot + @"\Classes"))
        {
            using (var p = cls.CreateSubKey(ProgId))
            {
                p.SetValue("", "ملف نهج");
                using (var ic = p.CreateSubKey("DefaultIcon")) ic.SetValue("", "\"" + midad + "\",0");
                using (var c = p.CreateSubKey(@"shell\open\command")) c.SetValue("", "\"" + midad + "\" \"%1\"");
            }
            foreach (var ext in Extensions)
                using (var k = cls.CreateSubKey(ext))
                {
                    k.SetValue("", ProgId);
                    using (var ow = k.CreateSubKey("OpenWithProgids")) ow.SetValue(ProgId, new byte[0], RegistryValueKind.None);
                }
        }

        // «فتح باستخدام»: ويندوز بيعرف إنه midad.exe بيفتح هالامتدادات
        using (var app = Hkcu().CreateSubKey(regRoot + @"\Classes\Applications\" + Path.GetFileName(midad)))
        {
            using (var c = app.CreateSubKey(@"shell\open\command")) c.SetValue("", "\"" + midad + "\" \"%1\"");
            using (var t = app.CreateSubKey("SupportedTypes")) foreach (var ext in Extensions) t.SetValue(ext, "");
        }

        // PATH للمستخدم
        using (var env = Hkcu().CreateSubKey(regRoot == "Software" ? "Environment" : regRoot + @"\Environment"))
        {
            string path = (string)env.GetValue("Path", "", RegistryValueOptions.DoNotExpandEnvironmentNames) ?? "";
            var parts = new List<string>(path.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries));
            parts.RemoveAll(x => SamePath(x, dir) || SamePath(x, Path.Combine(dir, "محرك")));
            parts.Add(binDir);
            env.SetValue("Path", string.Join(";", parts), RegistryValueKind.ExpandString);
        }

        // صف «إضافة/إزالة البرامج»
        using (var u = Hkcu().CreateSubKey(regRoot + @"\Microsoft\Windows\CurrentVersion\Uninstall\" + AppKey))
        {
            string un = Path.Combine(dir, "uninstall.exe");
            string extra = " /dir=\"" + dir + "\"" + (regRoot != "Software" ? " /regroot=\"" + regRoot + "\"" : "")
                + (shortcutDir != null ? " /shortcutdir=\"" + shortcutDir + "\"" : "");
            u.SetValue("DisplayName", DisplayName);
            u.SetValue("DisplayIcon", midad);
            u.SetValue("Publisher", "Nahj");
            u.SetValue("DisplayVersion", Version(dir));
            u.SetValue("InstallLocation", dir);
            u.SetValue("UninstallString", "\"" + un + "\"" + extra);
            u.SetValue("QuietUninstallString", "\"" + un + "\" /quiet" + extra);
            u.SetValue("NoModify", 1, RegistryValueKind.DWord);
            u.SetValue("NoRepair", 1, RegistryValueKind.DWord);
            u.SetValue("EstimatedSize", (int)(DirSize(dir) / 1024), RegistryValueKind.DWord);
        }

        foreach (var lnk in Links()) Shortcut(lnk, midad, dir);

        Notify();
        Log("installed ok");
        Say("خلص التثبيت.\n\nافتح «مِداد» من سطح المكتب أو قائمة ابدأ.\nوبالطرفية (نافذة جديدة): nahj ملف.نهج", false);
        return 0;
    }

    // ---------- الإزالة ----------
    static int Uninstall(string dir)
    {
        if (dir == null)
        {
#if UNINSTALLER
            dir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
#else
            dir = DefaultDir();
#endif
        }
        dir = Path.GetFullPath(dir);
        if (!quiet)
        {
            var r = MessageBox.Show("رح نشيل نهج ومحرر مِداد من:\n" + dir + "\n\nنكمّل؟", "إزالة نهج",
                MessageBoxButtons.OKCancel, MessageBoxIcon.Question,
                MessageBoxDefaultButton.Button1, MessageBoxOptions.RtlReading | MessageBoxOptions.RightAlign);
            if (r != DialogResult.OK) return 2;
        }
        Log("uninstall " + dir + " regroot=" + regRoot);

        using (var cls = Hkcu().OpenSubKey(regRoot + @"\Classes", true))
            if (cls != null)
            {
                foreach (var ext in Extensions)
                {
                    using (var k = cls.OpenSubKey(ext, true))
                    {
                        if (k == null) continue;
                        if ((k.GetValue("") as string) == ProgId) k.DeleteValue("", false);
                        using (var ow = k.OpenSubKey("OpenWithProgids", true)) if (ow != null) ow.DeleteValue(ProgId, false);
                    }
                    using (var k = cls.OpenSubKey(ext))
                        if (k != null && k.ValueCount == 0 && SubKeysEmpty(k)) { k.Close(); cls.DeleteSubKeyTree(ext, false); }
                }
                cls.DeleteSubKeyTree(ProgId, false);
                cls.DeleteSubKeyTree(@"Applications\midad.exe", false);
                cls.DeleteSubKeyTree(@"Applications\مِداد.exe", false);
            }

        using (var env = Hkcu().OpenSubKey(regRoot == "Software" ? "Environment" : regRoot + @"\Environment", true))
            if (env != null)
            {
                string path = (string)env.GetValue("Path", "", RegistryValueOptions.DoNotExpandEnvironmentNames) ?? "";
                var parts = new List<string>(path.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries));
                parts.RemoveAll(x => SamePath(x, dir) || SamePath(x, Path.Combine(dir, "محرك")));
                env.SetValue("Path", string.Join(";", parts), RegistryValueKind.ExpandString);
            }

        Hkcu().DeleteSubKeyTree(regRoot + @"\Microsoft\Windows\CurrentVersion\Uninstall\" + AppKey, false);

        foreach (var lnk in Links())
                if (File.Exists(lnk) && LinkTarget(lnk).StartsWith(dir, StringComparison.OrdinalIgnoreCase)) File.Delete(lnk);

        Notify();

        // الملفات: إذا المزيل نفسه جوّا المجلد، منحذف كل إشي غيره وبعدين cmd مخفي بيحذف الباقي بعد ما نطلع
        string self = Assembly.GetExecutingAssembly().Location;
        bool inside = self.StartsWith(dir + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase);
        if (Directory.Exists(dir))
        {
            foreach (var f in Directory.GetFiles(dir, "*", SearchOption.AllDirectories))
                if (!string.Equals(f, self, StringComparison.OrdinalIgnoreCase))
                    try { File.SetAttributes(f, FileAttributes.Normal); File.Delete(f); }
                    catch (Exception e) { Log("keep " + f + ": " + e.Message); }
            foreach (var d in Directory.GetDirectories(dir))
                TryDeleteDir(d);
            if (inside)
            {
                var psi = new ProcessStartInfo("cmd.exe",
                    "/c ping 127.0.0.1 -n 3 >nul & del /f /q \"" + self + "\" & rmdir \"" + dir + "\"");
                psi.CreateNoWindow = true; psi.WindowStyle = ProcessWindowStyle.Hidden; psi.UseShellExecute = false;
                Process.Start(psi);
            }
            else TryDeleteDir(dir);
        }
        Log("uninstalled ok");
        Say("انشال نهج ومحرر مِداد.", false);
        return 0;
    }

    // ---------- مساعدات ----------
    static RegistryKey Hkcu() { return Registry.CurrentUser; }

    static string EditorPath(string dir)
    {
        string editor = Path.Combine(dir, "مِداد.exe");
        return File.Exists(editor) ? editor : Path.Combine(dir, "midad.exe");
    }

    static string DefaultDir()
    {
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Nahj");
    }

    static string StartMenu()
    {
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs));
    }

    static string[] Links()
    {
        if (shortcutDir != null)
            return new[] { Path.Combine(shortcutDir, "مِداد (ابدأ).lnk"), Path.Combine(shortcutDir, "مِداد.lnk") };
        return new[] {
            Path.Combine(StartMenu(), "مِداد.lnk"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "مِداد.lnk") };
    }

    static bool SamePath(string a, string b)
    {
        return string.Equals(a.Trim().TrimEnd('\\'), b.Trim().TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
    }

    static bool SubKeysEmpty(RegistryKey k)
    {
        foreach (var n in k.GetSubKeyNames())
            using (var s = k.OpenSubKey(n))
                if (s == null || s.ValueCount > 0 || !SubKeysEmpty(s)) return false;
        return true;
    }

    static string Version(string dir)
    {
        string f = Path.Combine(dir, "VERSION.txt");
        return File.Exists(f) ? File.ReadAllText(f).Trim() : "0";
    }

    static long DirSize(string dir)
    {
        long n = 0;
        foreach (var f in Directory.GetFiles(dir, "*", SearchOption.AllDirectories)) n += new FileInfo(f).Length;
        return n;
    }

    static void TryDeleteDir(string d)
    {
        try
        {
            foreach (var f in Directory.GetFiles(d, "*", SearchOption.AllDirectories)) File.SetAttributes(f, FileAttributes.Normal);
            Directory.Delete(d, true);
        }
        catch (Exception e) { Log("keep dir " + d + ": " + e.Message); }
    }

    // اختصار بـIShellLinkW مباشرة: WScript.Shell بيرفض الأسماء العربية (بيكتبها «?» أو بيفشل)
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLinkCo { }
    [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
    interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder f, int cch, IntPtr fd, uint flags);
        void GetIDList(out IntPtr ppidl);
        void SetIDList(IntPtr pidl);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int cch);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int cch);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int cch);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string s);
        void GetHotkey(out short k);
        void SetHotkey(short k);
        void GetShowCmd(out int c);
        void SetShowCmd(int c);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder s, int cch, out int i);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int i);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string s, uint r);
        void Resolve(IntPtr hwnd, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
    }

    static void Shortcut(string lnk, string target, string workDir)
    {
        var l = (IShellLinkW)new ShellLinkCo();
        l.SetPath(target);
        l.SetWorkingDirectory(workDir);
        l.SetIconLocation(target, 0);
        l.SetDescription("مِداد: محرر لغة نهج");
        ((IPersistFile)l).Save(lnk, true);
        Marshal.FinalReleaseComObject(l);
    }

    static string LinkTarget(string lnk)
    {
        try
        {
            var l = (IShellLinkW)new ShellLinkCo();
            ((IPersistFile)l).Load(lnk, 0);
            var sb = new StringBuilder(1024);
            l.GetPath(sb, sb.Capacity, IntPtr.Zero, 4 /* SLGP_RAWPATH */);
            Marshal.FinalReleaseComObject(l);
            return sb.ToString();
        }
        catch { return ""; }
    }

    [DllImport("shell32.dll")] static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, UIntPtr w, string l, uint flags, uint timeout, out UIntPtr result);

    static void Notify()
    {
        SHChangeNotify(0x08000000, 0, IntPtr.Zero, IntPtr.Zero); // SHCNE_ASSOCCHANGED
        UIntPtr r;
        SendMessageTimeout((IntPtr)0xffff, 0x001A, UIntPtr.Zero, "Environment", 2, 3000, out r); // WM_SETTINGCHANGE
    }

    static void Say(string msg, bool error)
    {
        if (quiet) { Log(msg); return; }
        MessageBox.Show(msg, "نهج", MessageBoxButtons.OK, error ? MessageBoxIcon.Error : MessageBoxIcon.Information,
            MessageBoxDefaultButton.Button1, MessageBoxOptions.RtlReading | MessageBoxOptions.RightAlign);
    }

    static void Log(string s)
    {
        if (logPath == null) return;
        File.AppendAllText(logPath, DateTime.Now.ToString("HH:mm:ss ") + s + Environment.NewLine, new UTF8Encoding(false));
    }
}
