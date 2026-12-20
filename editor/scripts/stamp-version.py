#!/usr/bin/env python3
"""يوحّد اسم المنتج بمورد الإصدار لملف تنفيذي مبني (مِداد.exe) بعد الربط.

ليش: tauri-build بياخد productName من tauri.conf.json ويحطه اسم منتج ووصف ملف معًا. بدنا اسم المنتج واحد بكل ملفات الإصدار
(«نهج (nahj)»، مصدره lang0/src/config.rs متل lang0.exe) وعنوان المحرر «مِداد» يضل وصف الملف (والعنوان بنافذة ويندوز وبمدير المهام).
الأداة بتقرا مورد الإصدار من الملف، بتبدّل ProductName وFileDescription بس، وبترجّعه بـUpdateResource. باقي القيم (الإصدار، الناشر، الحقوق) ما بتتغيّر.

الاستعمال:  python editor/scripts/stamp-version.py مسار.exe [--product-name NAME] [--file-description NAME] [--dry]
الافتراضي: اسم المنتج من config.rs، ووصف الملف من productName بـeditor/src-tauri/tauri.conf.json.
بعد التشغيل بصمة الملف تتغيّر: اكتب midad.exe.profile بعده (editor/build.ps1 بيعمل هيك).
"""
import argparse
import ctypes
import json
import re
import struct
import sys
from ctypes import wintypes
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RT_VERSION = 16


def config_str(name: str) -> str:
    src = (ROOT / "lang0" / "src" / "config.rs").read_text(encoding="utf-8")
    m = re.search(r'pub const %s: &str = "([^"]*)";' % re.escape(name), src)
    if not m:
        raise SystemExit(f"{name} مش موجود بـlang0/src/config.rs")
    return m.group(1)


def unified_product_name() -> str:
    return f"{config_str('LANG_NAME_AR')} ({config_str('LANG_BRAND_LATIN')})"


def editor_display_name() -> str:
    conf = json.loads((ROOT / "editor" / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))
    return conf["productName"]


# ---- شجرة VS_VERSIONINFO
def align4(n: int) -> int:
    return (n + 3) & ~3


class Node:
    def __init__(self, key, wtype, value=b"", children=None):
        self.key, self.wtype, self.value, self.children = key, wtype, value, children or []


def parse(buf: bytes, off: int) -> Node:
    length, vlen, wtype = struct.unpack_from("<HHH", buf, off)
    end = off + length
    p = off + 6
    q = p
    while buf[q:q + 2] != b"\0\0":
        q += 2
    key = buf[p:q].decode("utf-16-le")
    p = align4(q + 2)
    vsize = vlen * 2 if wtype == 1 else vlen
    value = buf[p:p + vsize]
    p = align4(p + vsize)
    kids = []
    while p + 6 <= end:
        child = parse(buf, p)
        kids.append(child)
        p = align4(p + struct.unpack_from("<H", buf, p)[0])
    return Node(key, wtype, value, kids)


def build(n: Node) -> bytes:
    body = (n.key + "\0").encode("utf-16-le")
    body = struct.pack("<HHH", 0, 0, 0) + body
    body += b"\0" * (align4(len(body)) - len(body))
    body += n.value
    if n.children:
        body += b"\0" * (align4(len(body)) - len(body))
        parts = [build(c) for c in n.children]
        body += b"".join(p + b"\0" * (align4(len(p)) - len(p)) for p in parts[:-1]) + parts[-1]
    vlen = len(n.value) // 2 if n.wtype == 1 else len(n.value)
    return struct.pack("<HHH", len(body), vlen, n.wtype) + body[6:]


def string_node(key: str, text: str) -> Node:
    return Node(key, 1, (text + "\0").encode("utf-16-le"))


# ---- ويندوز
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
k32.LoadLibraryExW.restype = wintypes.HMODULE
k32.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
k32.FindResourceExW.restype = wintypes.HRSRC
k32.FindResourceExW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD]
k32.SizeofResource.restype = wintypes.DWORD
k32.SizeofResource.argtypes = [wintypes.HMODULE, wintypes.HRSRC]
k32.LoadResource.restype = wintypes.HGLOBAL
k32.LoadResource.argtypes = [wintypes.HMODULE, wintypes.HRSRC]
k32.LockResource.restype = ctypes.c_void_p
k32.LockResource.argtypes = [wintypes.HGLOBAL]
k32.FreeLibrary.argtypes = [wintypes.HMODULE]
k32.BeginUpdateResourceW.restype = wintypes.HANDLE
k32.BeginUpdateResourceW.argtypes = [wintypes.LPCWSTR, wintypes.BOOL]
k32.UpdateResourceW.restype = wintypes.BOOL
k32.UpdateResourceW.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD, ctypes.c_void_p, wintypes.DWORD]
k32.EndUpdateResourceW.restype = wintypes.BOOL
k32.EndUpdateResourceW.argtypes = [wintypes.HANDLE, wintypes.BOOL]


def read_version_blob(path: str):
    h = k32.LoadLibraryExW(path, None, 0x2)  # LOAD_LIBRARY_AS_DATAFILE
    if not h:
        raise SystemExit(f"ما قدرت أفتح {path}: {ctypes.WinError(ctypes.get_last_error())}")
    try:
        for lang in (0, 0x409, 0x401):
            r = k32.FindResourceExW(h, RT_VERSION, 1, lang)
            if r:
                data = ctypes.string_at(k32.LockResource(k32.LoadResource(h, r)), k32.SizeofResource(h, r))
                return data, lang
        raise SystemExit("ما في مورد إصدار (RT_VERSION) بالملف")
    finally:
        k32.FreeLibrary(h)


def write_version_blob(path: str, blob: bytes, lang: int):
    h = k32.BeginUpdateResourceW(path, False)
    if not h:
        raise SystemExit(f"ما قدرت أبدأ تحديث {path}: {ctypes.WinError(ctypes.get_last_error())}")
    buf = ctypes.create_string_buffer(blob, len(blob))
    ok = k32.UpdateResourceW(h, RT_VERSION, 1, lang, buf, len(blob))
    if not ok:
        k32.EndUpdateResourceW(h, True)
        raise SystemExit(f"UpdateResource فشل: {ctypes.WinError(ctypes.get_last_error())}")
    if not k32.EndUpdateResourceW(h, False):
        raise SystemExit(f"EndUpdateResource فشل: {ctypes.WinError(ctypes.get_last_error())}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("exe")
    ap.add_argument("--product-name")
    ap.add_argument("--file-description")
    ap.add_argument("--dry", action="store_true", help="اطبع بس بلا تعديل")
    a = ap.parse_args()
    product = a.product_name or unified_product_name()
    desc = a.file_description or editor_display_name()
    exe = str(Path(a.exe).resolve())
    blob, lang = read_version_blob(exe)
    root = parse(blob, 0)
    # الشجرة نفسها لازم تنعاد بالبايت نفسه قبل ما نغيّر شي (حماية من خطأ بالتحليل)
    if build(root) != blob:
        # الحشو الأخير قد يختلف بين الأدوات: نقبل لو القيم نفسها بعد إعادة التحليل
        if parse(build(root), 0).children and [c.key for c in parse(build(root), 0).children] != [c.key for c in root.children]:
            raise SystemExit("تحليل مورد الإصدار ما طابق الأصل")
    changed = 0
    for sfi in root.children:
        if sfi.key != "StringFileInfo":
            continue
        for table in sfi.children:
            have = {s.key: s for s in table.children}
            for k, v in (("ProductName", product), ("FileDescription", desc)):
                if k in have:
                    have[k].value = (v + "\0").encode("utf-16-le")
                else:
                    table.children.append(string_node(k, v))
                changed += 1
            table.children.sort(key=lambda s: s.key)
    if not changed:
        raise SystemExit("ما لقيت StringFileInfo")
    out = build(root)
    shown = {s.key: s.value.decode("utf-16-le").rstrip("\0") for sfi in root.children if sfi.key == "StringFileInfo" for t in sfi.children for s in t.children}
    print(f"ProductName = {shown.get('ProductName')} | FileDescription = {shown.get('FileDescription')} | FileVersion = {shown.get('FileVersion')}")
    if a.dry:
        return 0
    write_version_blob(exe, out, lang)
    return 0


if __name__ == "__main__":
    sys.exit(main())
