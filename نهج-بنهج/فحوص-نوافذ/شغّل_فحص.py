#!/usr/bin/env python3
"""حارس الفحص المخفي: بيشغّل برامج «ابنِ_فحص.py» على سطح مكتب منفصل وبيتأكد من النتائج.

  python -X utf8 شغّل_فحص.py [--out build/window-asm]

قواعد السلامة (ممنوع تتغيّر):
  - ولا برنامج بيفتح نافذة بيشتغل على «Default»؛ قبل أول واحد: فحص بلا نافذة إنه سطح مكتب الابن غير «Default».
  - على «Default» مسموح بس لبرنامجي الحارس (ما فيهم ولا نافذة).
  - لكل تشغيل مهلة، والقتل بس لعمليتنا (مقبضها وJob object بيموت مع الحارس). لا قتل بالاسم، لا SwitchDesktop، لا صوت.
  - طول ما البرنامج شغّال: «EnumDesktopWindows» على «Default» كل 10 ملي؛ أي نافذة إلنا = قتل فوري وسقوط.
"""
import argparse
import ctypes as C
import hashlib
import os
import struct
import sys
import threading
import time
from ctypes import wintypes as W

u = C.WinDLL("user32", use_last_error=True)
k = C.WinDLL("kernel32", use_last_error=True)
ENUM = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
H = W.HANDLE


def sig(dll, name, res, *args):
    f = getattr(dll, name)
    f.restype, f.argtypes = res, list(args)
    return f


CreateDesktopW = sig(u, "CreateDesktopW", H, W.LPCWSTR, C.c_void_p, C.c_void_p, W.DWORD, W.DWORD, C.c_void_p)
OpenDesktopW = sig(u, "OpenDesktopW", H, W.LPCWSTR, W.DWORD, W.BOOL, W.DWORD)
CloseDesktop = sig(u, "CloseDesktop", W.BOOL, H)
SetThreadDesktop = sig(u, "SetThreadDesktop", W.BOOL, H)
EnumDesktopWindows = sig(u, "EnumDesktopWindows", W.BOOL, H, ENUM, W.LPARAM)
GetWindowThreadProcessId = sig(u, "GetWindowThreadProcessId", W.DWORD, W.HWND, C.POINTER(W.DWORD))
GetClassNameW = sig(u, "GetClassNameW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
GetWindowTextW = sig(u, "GetWindowTextW", C.c_int, W.HWND, W.LPWSTR, C.c_int)
IsWindowVisible = sig(u, "IsWindowVisible", W.BOOL, W.HWND)
GetClientRect = sig(u, "GetClientRect", W.BOOL, W.HWND, C.POINTER(W.RECT))
PostMessageW = sig(u, "PostMessageW", W.BOOL, W.HWND, W.UINT, W.WPARAM, W.LPARAM)


class SA(C.Structure):
    _fields_ = [("n", W.DWORD), ("sd", C.c_void_p), ("inherit", W.BOOL)]


class SI(C.Structure):
    _fields_ = [("cb", W.DWORD), ("r", W.LPWSTR), ("desktop", W.LPWSTR), ("title", W.LPWSTR),
                ("x", W.DWORD), ("y", W.DWORD), ("w", W.DWORD), ("h", W.DWORD), ("xc", W.DWORD), ("yc", W.DWORD),
                ("fill", W.DWORD), ("flags", W.DWORD), ("show", W.WORD), ("r2", W.WORD), ("r3", C.c_void_p),
                ("i", H), ("o", H), ("e", H)]


class PI(C.Structure):
    _fields_ = [("hp", H), ("ht", H), ("pid", W.DWORD), ("tid", W.DWORD)]


class JOBLIMIT(C.Structure):
    _fields_ = [("a", C.c_int64), ("b", C.c_int64), ("flags", W.DWORD), ("minws", C.c_size_t), ("maxws", C.c_size_t),
                ("active", W.DWORD), ("affinity", C.c_size_t), ("priority", W.DWORD), ("sched", W.DWORD),
                ("io", C.c_uint64 * 6), ("pmem", C.c_size_t), ("jmem", C.c_size_t), ("peakp", C.c_size_t),
                ("peakj", C.c_size_t)]


CreateProcessW = sig(k, "CreateProcessW", W.BOOL, W.LPCWSTR, W.LPWSTR, C.c_void_p, C.c_void_p, W.BOOL, W.DWORD,
                     C.c_void_p, W.LPCWSTR, C.POINTER(SI), C.POINTER(PI))
CreateFileW = sig(k, "CreateFileW", H, W.LPCWSTR, W.DWORD, W.DWORD, C.POINTER(SA), W.DWORD, W.DWORD, H)
CloseHandle = sig(k, "CloseHandle", W.BOOL, H)
CreateJobObjectW = sig(k, "CreateJobObjectW", H, C.c_void_p, W.LPCWSTR)
SetInformationJobObject = sig(k, "SetInformationJobObject", W.BOOL, H, C.c_int, C.c_void_p, W.DWORD)
AssignProcessToJobObject = sig(k, "AssignProcessToJobObject", W.BOOL, H, H)
ResumeThread = sig(k, "ResumeThread", W.DWORD, H)
WaitForSingleObject = sig(k, "WaitForSingleObject", W.DWORD, H, W.DWORD)
GetExitCodeProcess = sig(k, "GetExitCodeProcess", W.BOOL, H, C.POINTER(W.DWORD))
TerminateProcess = sig(k, "TerminateProcess", W.BOOL, H, W.UINT)
GetProcessTimes = sig(k, "GetProcessTimes", W.BOOL, H, *[C.POINTER(C.c_uint64)] * 4)

# اللي مسموح يشتغل على «Default»: بلا أي نافذة
WINDOWLESS_ON_DEFAULT = {"حارس", "لازم-مخفي"}
failures = []
all_pids = []


def check(ok, name, detail=""):
    print(("  تمام  " if ok else "  سقط   ") + name + (("  [" + detail + "]") if detail else ""))
    if not ok:
        failures.append(name)
    return ok


def windows_of(desktop):
    found = []

    def one(hwnd, _):
        pid = W.DWORD()
        GetWindowThreadProcessId(hwnd, C.byref(pid))
        cls = C.create_unicode_buffer(128)
        GetClassNameW(hwnd, cls, 128)
        found.append((hwnd, pid.value, cls.value))
        return True

    EnumDesktopWindows(desktop, ENUM(one), 0)
    return found


def ours_on_default(default):
    return [w for w in windows_of(default) if w[1] in all_pids or w[2] == "NahjWindow"]


def cpu_ms(hp):
    t = [C.c_uint64() for _ in range(4)]
    GetProcessTimes(hp, *[C.byref(x) for x in t])
    return (t[2].value + t[3].value) / 10000


class Desktops:
    def __init__(self):
        self.default = OpenDesktopW("Default", 0, False, 0x0041)  # READOBJECTS | ENUMERATE
        self.name = "nahj-g2-%d" % os.getpid()
        self.hidden = CreateDesktopW(self.name, None, None, 0, 0x10000000, None)
        if not self.default or not self.hidden:
            raise SystemExit("ما قدرت أفتح سطح المكتب: %d" % C.get_last_error())


def run(d, out, tag, cmdline, on_default=False, nahj_test=True, timeout=30.0, drive=None):
    """(رمز الخروج أو None للمهلة، stdout، stderr). «drive» بتشتغل بخيط مربوط بالسطح المخفي."""
    if on_default and tag not in WINDOWLESS_ON_DEFAULT:
        raise SystemExit("ممنوع: %s على Default" % tag)
    logs = os.path.join(out, "logs")
    os.makedirs(logs, exist_ok=True)
    os.makedirs(os.path.join(out, "run"), exist_ok=True)
    label = tag + ("-default" if on_default else "") + ("" if nahj_test else "-بلا-متغير")
    sa = SA(C.sizeof(SA), None, True)
    paths = [os.path.join(logs, label + e) for e in (".out", ".err")]
    fo, fe = [CreateFileW(p, 0x40000000, 1, C.byref(sa), 2, 0x80, None) for p in paths]
    fi = CreateFileW("NUL", 0x80000000, 3, C.byref(sa), 3, 0x80, None)
    env = dict(os.environ)
    env.pop("NAHJ_TEST", None)
    if nahj_test:
        env["NAHJ_TEST"] = "1"
    block = C.create_unicode_buffer("".join("%s=%s\0" % kv for kv in sorted(env.items())) + "\0")
    si = SI()
    si.cb = C.sizeof(si)
    si.desktop = "WinSta0\\" + ("Default" if on_default else d.name)
    si.flags = 0x100  # STARTF_USESTDHANDLES
    si.i, si.o, si.e = fi, fo, fe
    pi = PI()
    job = CreateJobObjectW(None, None)
    limit = JOBLIMIT()
    limit.flags = 0x2000  # KILL_ON_JOB_CLOSE
    if not job or not SetInformationJobObject(job, 9, C.byref(limit), C.sizeof(limit)):
        raise SystemExit("job: %d" % C.get_last_error())
    # CREATE_NO_WINDOW | CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT
    if not CreateProcessW(None, C.create_unicode_buffer(cmdline), None, None, True, 0x08000404, block,
                          os.path.join(out, "run"), C.byref(si), C.byref(pi)):
        raise SystemExit("CreateProcess %s: %d" % (tag, C.get_last_error()))
    rc = W.DWORD()
    try:
        if not AssignProcessToJobObject(job, pi.hp):
            TerminateProcess(pi.hp, 99)
            raise SystemExit("assign job: %d" % C.get_last_error())
        all_pids.append(pi.pid)
        ResumeThread(pi.ht)
        driver = None
        if drive and not on_default:
            def body():
                if not SetThreadDesktop(d.hidden):
                    check(False, tag + ": SetThreadDesktop", str(C.get_last_error()))
                    return
                drive(d, pi)
            driver = threading.Thread(target=body, daemon=True)
            driver.start()
        end = time.monotonic() + timeout
        timed_out = False
        while WaitForSingleObject(pi.hp, 10) != 0:
            if ours_on_default(d.default):
                TerminateProcess(pi.hp, 98)
                raise SystemExit("خطر: نافذة إلنا على Default! انقتل البرنامج %s" % tag)
            if time.monotonic() > end:
                TerminateProcess(pi.hp, 97)
                WaitForSingleObject(pi.hp, 5000)
                timed_out = True
                break
        GetExitCodeProcess(pi.hp, C.byref(rc))
        if driver:
            driver.join(10)
    finally:
        for h in (job, pi.ht, pi.hp, fi, fo, fe):
            CloseHandle(h)
    text = [open(p, "rb").read().decode("utf-8", "replace").replace("\r\n", "\n") for p in paths]
    return (None if timed_out else rc.value), text[0], text[1]


def find_window(d, pid, seconds=10.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        for hwnd, owner, cls in windows_of(d.hidden):
            if owner == pid and cls == "NahjWindow" and IsWindowVisible(hwnd):
                return hwnd
        time.sleep(0.02)
    return None


seen = {}


def describe(tag, hwnd):
    title = C.create_unicode_buffer(128)
    GetWindowTextW(hwnd, title, 128)
    rect = W.RECT()
    GetClientRect(hwnd, C.byref(rect))
    seen[tag] = (title.value, rect.right, rect.bottom)


def drive_click(d, pi):
    hwnd = find_window(d, pi.pid)
    if not check(bool(hwnd), "مثال-ضغطة: النافذة ظاهرة على السطح المخفي"):
        return
    describe("ضغطة", hwnd)
    time.sleep(0.5)
    before = cpu_ms(pi.hp)
    time.sleep(1.0)
    seen["cpu-idle"] = cpu_ms(pi.hp) - before
    PostMessageW(hwnd, 513, 1, (130 << 16) | 150)
    time.sleep(0.4)
    PostMessageW(hwnd, 16, 0, 0)


def drive_ball(d, pi):
    hwnd = find_window(d, pi.pid)
    if not check(bool(hwnd), "مثال-كرة: النافذة ظاهرة على السطح المخفي"):
        return
    describe("كرة", hwnd)
    PostMessageW(hwnd, 256, 39, 0)
    before, start = cpu_ms(pi.hp), time.monotonic()
    time.sleep(1.5)
    seen["cpu-ball"] = (cpu_ms(pi.hp) - before, (time.monotonic() - start) * 1000)
    PostMessageW(hwnd, 16, 0, 0)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", default=os.environ.get("NAHJ_BUILD_ROOT", "build") + '/window-asm')
    out = os.path.abspath(p.parse_args().out)
    d = Desktops()
    exe = lambda name: '"%s"' % os.path.join(out, "exe", name + ".exe")
    before_all = windows_of(d.default)
    print("سطح مكتب الفحص:", d.name, "| نوافذ على Default قبل:", len(before_all),
          "| منها إلنا:", len(ours_on_default(d.default)))
    check(len(before_all) > 0, "تعداد نوافذ Default شغّال")

    # ===== 1) قبل أي نافذة: وين بيشتغل الابن؟ =====
    probe = ("import ctypes as c;u=c.windll.user32;k=c.windll.kernel32;u.GetThreadDesktop.restype=c.c_void_p;"
             "h=u.GetThreadDesktop(k.GetCurrentThreadId());b=c.create_unicode_buffer(256);"
             "u.GetUserObjectInformationW(c.c_void_p(h),2,b,512,None);print(b.value)")
    rc, so, se = run(d, out, "مسبار", '"%s" -I -c "%s"' % (sys.executable, probe))
    ok = check(rc == 0 and so.strip() == d.name, "مسبار بلا نافذة: سطح مكتب الابن مش Default", "%r %r" % (so.strip(), rc))
    rc, so, se = run(d, out, "حارس", exe("حارس"))
    ok = check(rc == 0 and so == "مرّ\n", "الحارس على السطح المخفي مع NAHJ_TEST=1 بيمرّق", "rc %s" % rc) and ok
    rc, so, se = run(d, out, "حارس", exe("حارس"), on_default=True)
    ok = check(rc == 3 and so == "" and "ممنوع تبين نافذة وقت الفحص" in se,
               "الحارس على Default مع NAHJ_TEST=1 بيوقف", "rc %s، %s" % (rc, se.strip())) and ok
    rc, so, se = run(d, out, "حارس", exe("حارس"), on_default=True, nahj_test=False)
    ok = check(rc == 0 and so == "مرّ\n", "الحارس بلا NAHJ_TEST بيمرّق", "rc %s" % rc) and ok
    rc, so, se = run(d, out, "لازم-مخفي", exe("لازم-مخفي"), on_default=True, nahj_test=False)
    ok = check(rc == 3, "حزام برامج الفحص على Default بيوقف حتى بلا NAHJ_TEST", "rc %s" % rc) and ok
    rc, so, se = run(d, out, "لازم-مخفي", exe("لازم-مخفي"))
    ok = check(rc == 0, "حزام برامج الفحص على المخفي بيمرّق", "rc %s" % rc) and ok
    if not ok:
        raise SystemExit("وقّفت قبل أي نافذة: فحوص السلامة ما نجحت")

    # ===== 2) بلا نافذة =====
    rc, so, se = run(d, out, "خطأ", exe("خطأ"))
    check(rc == 1 and so == "قبل\n" and se == "خطأ: جرّبنا الخطأ\n", "خام_خطأ_نافذة", "rc %s %r %r" % (rc, so, se))
    first4 = 0x0646 | (0x0648 << 16)
    expected = ["0", "123456789012", "0", "0", "-2", "-2147483648", "0", "-1", "0", "19778", "5", str(first4),
                "2047", "5", "4095", "0", "صح", "77"]
    rc, so, se = run(d, out, "أوليات", exe("أوليات"))
    check(rc == 0 and so.split("\n")[:-1] == expected, "الأوليّات (%d سطر)" % len(expected),
          "" if so.split("\n")[:-1] == expected else "rc %s %r %r" % (rc, so, se))

    # ===== 3) نافذة حقيقية =====
    bmp = os.path.join(out, "run", "رسم.bmp")
    if os.path.exists(bmp):
        os.remove(bmp)
    rc, so, se = run(d, out, "رسم", exe("رسم"), timeout=40)
    print("---- رسم ----\n" + so + se + "-------------")
    values = {}
    for line in so.split("\n"):
        words = line.split(" ")
        values[words[0] if len(words) < 3 else " ".join(words[:-1])] = words[-1]
    lines = so.split("\n")
    check(rc == 0, "رسم: رمز الخروج 0 بعد WM_CLOSE بـPostMessageW", "rc %s %s" % (rc, se.strip()))
    for want in ("مفتوحة صح", "داخل 400 300", "أحمر 16711680", "أبيض 16777215", "أزرق -16776961", "أخضر -16711936",
                 "حفظ صح", "حدث إغلاق", "مفتوحة خطأ", "تدمّرت 1", "بعد الإغلاق إغلاق", "تانية صح []", "تمام"):
        check(want in lines, "رسم: " + want)

    def number(prefix):
        for line in lines:
            if line.startswith(prefix + " "):
                return int(line[len(prefix) + 1:])
        return -1

    check(100 < number("بكسلات النص") < 4000, "النص العربي رسم بكسلات", str(number("بكسلات النص")))
    check(0 <= number("رسمات بالثانية") <= 2, "WM_PAINT ما بتتكرر (≤2 بثانية)", str(number("رسمات بالثانية")))
    check(number("رسمات بعد الإلغاء") == 1, "شاهد العدّاد: إلغاء واحد = رسمة واحدة", str(number("رسمات بعد الإلغاء")))
    check(number("رسمات الكل") >= 2 and number("نسخ ناجحة") >= 2, "wndproc رسمت: WM_PAINT وBitBlt ناجح",
          "%d / %d" % (number("رسمات الكل"), number("نسخ ناجحة")))
    if check(os.path.exists(bmp), "ملف BMP انحفظ", bmp):
        data = open(bmp, "rb").read()
        size, offset = struct.unpack_from("<I4xI", data, 2)
        width, height = struct.unpack_from("<ii", data, 18)
        pixel = lambda x, y: struct.unpack_from("<I", data, offset + (y * width + x) * 4)[0] & 0xFFFFFF
        check(data[:2] == b"BM" and size == len(data) == 54 + 400 * 300 * 4 and (width, height) == (400, -300),
              "رأس BMP", "%d بايت، %dx%d" % (len(data), width, height))
        check((pixel(50, 50), pixel(250, 100), pixel(70, 200)) == (0xFF0000, 0x0000FF, 0x00FF00), "بكسلات الملف")
        print("  بصمة BMP:", hashlib.sha256(data).hexdigest(), bmp)
        try:
            from PIL import Image
            Image.open(bmp).convert("RGB").save(os.path.join(out, "run", "رسم.png"))
        except ImportError:
            pass

    # ===== 4) المثالين الحقيقيين، والأحداث من برّا =====
    rc, so, se = run(d, out, "مثال-ضغطة", exe("مثال-ضغطة"), drive=drive_click)
    check(rc == 0 and so == "ضغطة عند 150 130\n", "مثال-ضغطة: ضغطة وبعدها WM_CLOSE من برّا ← خروج 0",
          "rc %s %r %s" % (rc, so, se.strip()))
    check(seen.get("cpu-idle", 1e9) <= 50, "مثال-ضغطة وهو مستني: بلا دوران", "%.0f ملي معالج بثانية" % seen.get("cpu-idle", -1))
    rc, so, se = run(d, out, "مثال-كرة", exe("مثال-كرة"), drive=drive_ball)
    check(rc == 0 and so == "", "مثال-كرة: مفتاح وبعدها WM_CLOSE ← خروج 0", "rc %s %s" % (rc, se.strip()))
    print("  النوافذ:", {n: seen[n] for n in ("ضغطة", "كرة") if n in seen})
    if "cpu-ball" in seen:
        print("  مثال-كرة: %.0f ملي معالج خلال %.0f ملي" % seen["cpu-ball"])

    after = ours_on_default(d.default)
    check(not after, "ولا نافذة إلنا على Default بعد الفحص",
          "%d عملية: %s" % (len(all_pids), " ".join(map(str, all_pids))))
    CloseDesktop(d.hidden)
    CloseDesktop(d.default)
    print("النتيجة:", "نجح كله" if not failures else "سقط %d" % len(failures))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
