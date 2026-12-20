using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net;
using System.Runtime.InteropServices;
using System.Reflection;
using System.Security.Cryptography.X509Certificates;
using Microsoft.Win32;

static class WebView2Prerequisite
{
    // The offline installer is embedded as the resource "webview2.exe" (Microsoft's Evergreen Standalone Installer, x64, unmodified).
    // It runs only when no WebView2 Runtime is registered. The download below is a fallback for setup files built without the resource.
    const string BootstrapperUrl = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
    const string DownloadPage = "https://developer.microsoft.com/microsoft-edge/webview2/";
    const string InstallerName = "MicrosoftEdgeWebView2RuntimeInstallerX64.exe";
    const string ResourceName = "webview2.exe";
    // Documented client key of the Evergreen Runtime; its "pv" value is the installed version.
    const string ClientKey = @"EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const int MaxBootstrapperBytes = 8 * 1024 * 1024;
    const int RequestTimeout = 20000;

    public static void Ensure(string editor, Action<string> log)
    {
        if (RuntimeInstalled(log)) {
            log("WebView2: available");
            return;
        }

        string temp = Path.Combine(Path.GetTempPath(), "nahj-webview2-" + Guid.NewGuid().ToString("N"));
        string setup = Path.Combine(temp, InstallerName);
        bool bundled = false;
        try {
            Directory.CreateDirectory(temp);
            bundled = ExtractBundled(setup);
            if (bundled) {
                log("WebView2: not installed; running the bundled offline installer");
            } else {
                log("WebView2: not installed and no bundled installer; downloading Microsoft Evergreen Bootstrapper");
                DownloadBootstrapper(setup);
            }
            Process launch;
            // Keep the verified file read-only until the launcher has opened it.
            using (var locked = new FileStream(setup, FileMode.Open, FileAccess.Read, FileShare.Read)) {
                if (!HasMicrosoftSignature(setup))
                    throw new InvalidOperationException("تعذر التحقق من توقيع مايكروسوفت على ملف التثبيت.");
                launch = Process.Start(StartInfo(setup, "/silent /install"));
            }
            using (var installer = launch) {
                if (installer == null || !installer.WaitForExit(5 * 60 * 1000))
                    throw new TimeoutException("استغرق تثبيت المكوّن أكثر من خمس دقائق.");
                log("WebView2: installer exit 0x" + installer.ExitCode.ToString("X8", CultureInfo.InvariantCulture));
                if (!RuntimeInstalled(log))
                    throw new InvalidOperationException("لم يصبح المكوّن جاهزًا بعد التثبيت. رمز مثبّت مايكروسوفت 0x" +
                        installer.ExitCode.ToString("X8", CultureInfo.InvariantCulture) + ".");
            }
            log("WebView2: available after installing");
        }
        catch (Exception e) {
            log("WebView2: " + e);
            throw new InvalidOperationException(
                "يتطلب مِداد مكوّن WebView2 Runtime. تعذر تجهيزه تلقائيًا.\n\n" +
                (bundled
                    ? "أعد تشغيل مثبّت نهج، فإن تكرر الخطأ فثبّت WebView2 Runtime من صفحة مايكروسوفت الرسمية ثم أعد التشغيل.\n"
                    : "تحقق من اتصال الإنترنت، أو ثبّت WebView2 Runtime من صفحة مايكروسوفت الرسمية، ثم أعد تشغيل مثبّت نهج.\n") +
                "\u202A" + DownloadPage + "\u202C", e);
        }
        finally {
            try { if (File.Exists(setup)) File.Delete(setup); } catch (IOException) {} catch (UnauthorizedAccessException) {}
            try { if (Directory.Exists(temp)) Directory.Delete(temp); } catch (IOException) {} catch (UnauthorizedAccessException) {}
        }
    }

    static bool ExtractBundled(string file)
    {
        using (var input = Assembly.GetExecutingAssembly().GetManifestResourceStream(ResourceName)) {
            if (input == null) return false;
            using (var output = new FileStream(file, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                var buffer = new byte[1 << 20];
                int count;
                while ((count = input.Read(buffer, 0, buffer.Length)) > 0) output.Write(buffer, 0, count);
            }
            return true;
        }
    }

    static ProcessStartInfo StartInfo(string file, string args)
    {
        return new ProcessStartInfo(file, args) {
            UseShellExecute = false,
            CreateNoWindow = true,
            WorkingDirectory = Path.GetDirectoryName(file)
        };
    }

    // The documented detection: a non-empty "pv" under the Evergreen client key, machine-wide (64-bit view, WOW6432Node)
    // or per-user. A 32-bit machine keeps the key outside WOW6432Node. "0.0.0.0" means removed.
    static bool RuntimeInstalled(Action<string> log)
    {
        var places = new[] {
            new KeyPlace(RegistryHive.LocalMachine, @"SOFTWARE\WOW6432Node\Microsoft\" + ClientKey),
            new KeyPlace(RegistryHive.LocalMachine, @"SOFTWARE\Microsoft\" + ClientKey),
            new KeyPlace(RegistryHive.CurrentUser, @"Software\Microsoft\" + ClientKey)
        };
        foreach (var place in places) {
            using (var root = RegistryKey.OpenBaseKey(place.Hive, RegistryView.Registry64))
            using (var key = root.OpenSubKey(place.SubKey)) {
                string pv = key == null ? null : key.GetValue("pv") as string;
                if (!string.IsNullOrEmpty(pv) && pv != "0.0.0.0") {
                    log("WebView2: registered " + place.Hive + "\\" + place.SubKey + " pv=" + pv);
                    return true;
                }
            }
        }
        return false;
    }

    struct KeyPlace
    {
        public RegistryHive Hive;
        public string SubKey;
        public KeyPlace(RegistryHive hive, string path) { Hive = hive; SubKey = path; }
    }

    static bool MicrosoftHttps(Uri url)
    {
        return string.Equals(url.Scheme, Uri.UriSchemeHttps, StringComparison.OrdinalIgnoreCase)
            && url.IsDefaultPort && string.IsNullOrEmpty(url.UserInfo)
            && (url.Host.Equals("microsoft.com", StringComparison.OrdinalIgnoreCase)
                || url.Host.EndsWith(".microsoft.com", StringComparison.OrdinalIgnoreCase));
    }

    static void DownloadBootstrapper(string file)
    {
        // The .NET Framework 4 compiler predates the enum member for TLS 1.2.
        ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072;
        var url = new Uri(BootstrapperUrl);
        var stopwatch = Stopwatch.StartNew();
        for (int redirects = 0; redirects < 6; redirects++) {
            if (!MicrosoftHttps(url)) throw new InvalidOperationException("عنوان تنزيل WebView2 ليس عنوان HTTPS رسميًا لمايكروسوفت.");
            var request = (HttpWebRequest)WebRequest.Create(url);
            request.AllowAutoRedirect = false;
            request.Timeout = RequestTimeout;
            request.ReadWriteTimeout = RequestTimeout;
            using (var response = (HttpWebResponse)request.GetResponse()) {
                int code = (int)response.StatusCode;
                if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                    string location = response.Headers[HttpResponseHeader.Location];
                    if (!Uri.TryCreate(url, location, out url))
                        throw new InvalidOperationException("رابط إعادة توجيه تنزيل WebView2 غير صالح.");
                    continue;
                }

                if (code != 200 || response.ContentLength > MaxBootstrapperBytes)
                    throw new InvalidOperationException("لم يرسل خادم مايكروسوفت ملف تثبيت WebView2 المتوقع.");
                using (var input = response.GetResponseStream())
                using (var output = new FileStream(file, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                    var buffer = new byte[32768];
                    int count;
                    while ((count = input.Read(buffer, 0, buffer.Length)) > 0) {
                        if (output.Length + count > MaxBootstrapperBytes || stopwatch.ElapsedMilliseconds > 60000)
                            throw new InvalidOperationException("تجاوز تنزيل مثبّت WebView2 الحجم أو الوقت المتوقع.");
                        output.Write(buffer, 0, count);
                    }
                }
                return;
            }
        }
        throw new InvalidOperationException("تجاوز رابط تنزيل WebView2 عدد التحويلات المتوقع.");
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct TrustFile
    {
        public int Size;
        [MarshalAs(UnmanagedType.LPWStr)] public string Path;
        public IntPtr Handle, Subject;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct TrustData
    {
        public int Size;
        public IntPtr Policy, Sip;
        public int Ui, Checks, Choice;
        public IntPtr File;
        public int Action;
        public IntPtr State, Url;
        public int Flags, Context;
        public IntPtr SignatureSettings;
    }

    // Only the initial fields of CRYPT_PROVIDER_CERT are needed to obtain the verified signer.
    [StructLayout(LayoutKind.Sequential)]
    struct ProviderCert
    {
        public int Size;
        public IntPtr Context;
    }

    static bool HasMicrosoftSignature(string path)
    {
        var action = new Guid("00AAC56B-CD44-11d0-8CC2-00C04FC295EE");
        var file = new TrustFile { Size = Marshal.SizeOf(typeof(TrustFile)), Path = path };
        IntPtr filePointer = Marshal.AllocHGlobal(file.Size);
        Marshal.StructureToPtr(file, filePointer, false);
        var trust = new TrustData {
            Size = Marshal.SizeOf(typeof(TrustData)),
            Ui = 2,             // WTD_UI_NONE
            Choice = 1,         // WTD_CHOICE_FILE
            File = filePointer,
            Action = 1,         // WTD_STATEACTION_VERIFY
            Flags = 128         // WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT
        };
        try {
            if (WinVerifyTrust(new IntPtr(-1), ref action, ref trust) != 0) return false;
            IntPtr data = WTHelperProvDataFromStateData(trust.State);
            if (data == IntPtr.Zero) return false;
            IntPtr signer = WTHelperGetProvSignerFromChain(data, 0, false, 0);
            if (signer == IntPtr.Zero) return false;
            IntPtr result = WTHelperGetProvCertFromChain(signer, 0);
            if (result == IntPtr.Zero) return false;
            var cert = (ProviderCert)Marshal.PtrToStructure(result, typeof(ProviderCert));
            if (cert.Context == IntPtr.Zero) return false;
            using (var verifiedSigner = new X509Certificate2(cert.Context))
                return string.Equals(verifiedSigner.GetNameInfo(X509NameType.SimpleName, false),
                    "Microsoft Corporation", StringComparison.OrdinalIgnoreCase);
        }
        finally {
            trust.Action = 2; // WTD_STATEACTION_CLOSE
            WinVerifyTrust(new IntPtr(-1), ref action, ref trust);
            Marshal.DestroyStructure(filePointer, typeof(TrustFile));
            Marshal.FreeHGlobal(filePointer);
        }
    }

    [DllImport("wintrust.dll")]
    static extern int WinVerifyTrust(IntPtr window, ref Guid action, ref TrustData data);
    [DllImport("wintrust.dll")]
    static extern IntPtr WTHelperProvDataFromStateData(IntPtr state);
    [DllImport("wintrust.dll")]
    static extern IntPtr WTHelperGetProvSignerFromChain(IntPtr data, uint index, [MarshalAs(UnmanagedType.Bool)] bool counterSigner, uint counterIndex);
    [DllImport("wintrust.dll")]
    static extern IntPtr WTHelperGetProvCertFromChain(IntPtr signer, uint index);
}
