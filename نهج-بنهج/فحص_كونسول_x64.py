#!/usr/bin/env python3
"""«اسأل» من كونسول حقيقية بلا نافذة (CREATE_NO_WINDOW): منحقن المفاتيح ومنقارن شاشة exe بشاشة المحرك.
  python فحص_كونسول_x64.py مترجم.exe lang0.exe"""
import ctypes, os, subprocess, sys, tempfile, time
from ctypes import wintypes as w

sys.stdout.reconfigure(encoding="utf-8")
k = ctypes.WinDLL("kernel32", use_last_error=True)
k.CreateFileW.restype = w.HANDLE
k.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, ctypes.c_void_p, w.DWORD, w.DWORD, w.HANDLE]

class Key(ctypes.Structure):
    _fields_ = [("down", w.BOOL), ("repeat", w.WORD), ("vk", w.WORD), ("scan", w.WORD), ("char", w.WCHAR), ("state", w.DWORD)]
class Record(ctypes.Structure):
    _fields_ = [("type", w.WORD), ("pad", w.WORD), ("key", Key)]
class Coord(ctypes.Structure):
    _fields_ = [("x", w.SHORT), ("y", w.SHORT)]
class Info(ctypes.Structure):
    _fields_ = [("size", Coord), ("cursor", Coord), ("attr", w.WORD), ("window", w.SHORT * 4), ("max", Coord)]
k.ReadConsoleOutputCharacterW.argtypes = [w.HANDLE, w.LPWSTR, w.DWORD, Coord, ctypes.POINTER(w.DWORD)]
k.WriteConsoleInputW.argtypes = [w.HANDLE, ctypes.c_void_p, w.DWORD, ctypes.POINTER(w.DWORD)]
k.GetConsoleScreenBufferInfo.argtypes = [w.HANDLE, ctypes.POINTER(Info)]

def run(args, typed):
    p = subprocess.Popen(args, creationflags=0x08000000)
    k.FreeConsole()
    for _ in range(200):
        if k.AttachConsole(p.pid):
            break
        time.sleep(0.01)
    else:
        p.kill()
        raise OSError("AttachConsole")
    inp = k.CreateFileW("CONIN$", 0xC0000000, 3, None, 3, 0, None)
    out = k.CreateFileW("CONOUT$", 0xC0000000, 3, None, 3, 0, None)
    try:
        time.sleep(0.3)
        records = []
        for c in typed:
            vk, state = (13, 0) if c == "\r" else (90, 8) if c == "\x1a" else (0, 0)
            for down in (1, 0):
                records.append(Record(1, 0, Key(down, 1, vk, 0, c, state)))
        done = w.DWORD()
        for i in range(0, len(records), 512):
            part = records[i:i + 512]
            k.WriteConsoleInputW(inp, (Record * len(part))(*part), len(part), ctypes.byref(done))
        try:
            code = p.wait(timeout=30)
        except subprocess.TimeoutExpired:
            p.kill()
            code = "timeout"
        info = Info()
        k.GetConsoleScreenBufferInfo(out, ctypes.byref(info))
        rows = []
        for y in range(info.cursor.y + 1):
            buf = ctypes.create_unicode_buffer(info.size.x + 1)
            k.ReadConsoleOutputCharacterW(out, buf, info.size.x, Coord(0, y), ctypes.byref(done))
            rows.append(buf[:done.value].rstrip())
        return code, "\n".join(rows)
    finally:
        k.CloseHandle(inp)
        k.CloseHandle(out)
        k.FreeConsole()

ask = 'لكل ي من 1 إلى %d\n    ليكن ج = اسأل "سؤال {ي}: "\n    اطبع "«{ج}»" و (طول (نص ج)) و (نوع_القيمة ج)\n'
CASES = [
    ("عربي-وأرقام", ask % 4, "مجدي\r12\r١٢٫٥\r\r"),
    ("طويل", 'ليكن س = اسأل "نص: "\nاطبع طول س\nليكن ص = اسأل "كمان: "\nاطبع ص\n', "ا" * 5000 + "\rتمام\r"),
    ("ctrl-z-بنص-السطر", ask % 2, "ab\x1acd\rx\r"),
    ("ctrl-z-نهاية", 'اطبع "قبل"\nاطبع اسأل "? "\n', "\x1a\r"),
    ("عدد", 'اطبع (اسأل_عدد "عدد؟ ") + 1\n', "لا\r41\r"),
]
tmp = tempfile.mkdtemp(prefix="nahj-x64-console-")
failed = 0
for number, (name, source, typed) in enumerate(CASES):
    src, exe = os.path.join(tmp, "c%d.nahj" % number), os.path.join(tmp, "c%d.exe" % number)
    open(src, "w", encoding="utf-8", newline="\n").write(source)
    subprocess.run([sys.argv[1], src, exe], check=True, timeout=300, capture_output=True)
    e, x = run([sys.argv[2], src], typed), run([exe], typed)
    # نص رسالة الخطأ (stderr) أقصر بنسخة x64: منقارن اللي قبله
    cut = lambda s: s.split("خطأ X")[0].split("خطأ [")[0]
    ok = e[0] == x[0] and cut(e[1]) == cut(x[1])
    failed += not ok
    print(name, "match" if ok else "DIFF", "rc", e[0], x[0], "chars", len(x[1]))
    if not ok:
        print(" engine:", repr(e[1][-600:]))
        print(" x64:   ", repr(x[1][-600:]))
    elif number == 0:
        print(x[1])
sys.exit(1 if failed else 0)
