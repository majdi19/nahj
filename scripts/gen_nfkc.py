"""Generates lang0/src/nfkc.bin: the compact NFKC tables used by lang0/src/nfkc.rs.

Source: the tables of the `unicode-normalization` crate (version below, Unicode 18) read as text from the cargo registry
(the crate stays as a dev-dependency: lang0/tests/nfkc_oracle.rs checks the compact version against it).
Run:  python scripts/gen_nfkc.py [path/to/unicode-normalization-0.1.26/src/tables.rs]
Format (all numbers are LEB128 varints): 8 stream lengths, then the 8 streams:
  mk  key deltas (key - previous - 1) of the full NFKD map (canonical entries merged with the compatibility ones)
  ml  length - 1 of each map entry
  mf  first target char of each entry, zigzag delta from the previous entry's first target
  mr  the other target chars, raw
  cc  canonical combining classes as runs: (start - previous end, class, run length - 1)
  pa  composition pairs sorted by (a, b): a delta
  pb  b raw
  pc  zigzag (composite - a)
"""
import glob, os, re, sys

VERSION = "unicode-normalization-0.1.26"
path = sys.argv[1] if len(sys.argv) > 1 else glob.glob(os.path.expanduser(f"~/.cargo/registry/src/*/{VERSION}/src/tables.rs"))[0]
t = open(path, encoding="utf8").read()
BS = chr(92)


def block(name):
    return re.search(r"const " + name + r": &\[[^\]]*\] = &\[(.*?)\n\];", t, re.S).group(1)


def hexes(b):
    return [int(x, 16) for x in re.findall(r"0x([0-9A-Fa-f]+)", b)]


ccc = {}
for k in hexes(block("CANONICAL_COMBINING_CLASS_KV")):
    ccc[k >> 8] = k & 0xFF
comp = {}
pat = r"\(0x([0-9A-Fa-f]+), '" + BS * 2 + "u" + BS + r"{([0-9A-Fa-f]+)" + BS + r"}'\)"
for a, b in re.findall(pat, block("COMPOSITION_TABLE_KV")):
    k = int(a, 16)
    comp[(k >> 16, k & 0xFFFF)] = int(b, 16)
astral = re.search(r"fn composition_table_astral.*?\n\}", t, re.S).group(0)
u = "'" + BS * 2 + "u" + BS + "{([0-9A-Fa-f]+)" + BS + "}'"
for a, b, c in re.findall(r"\(" + u + ", " + u + r"\) => Some\(" + u + r"\)", astral):
    comp[(int(a, 16), int(b, 16))] = int(c, 16)


def decomp(kv, chars):
    cs = [int(x, 16) for x in re.findall(u, block(chars))]
    out = {}
    for k, s, l in re.findall(r"\(0x([0-9A-Fa-f]+), \(0x([0-9A-Fa-f]+), 0x([0-9A-Fa-f]+)\)\)", block(kv)):
        s = int(s, 16); l = int(l, 16)
        out[int(k, 16)] = cs[s:s + l]
    return out


M = decomp("CANONICAL_DECOMPOSED_KV", "CANONICAL_DECOMPOSED_CHARS")
M.update(decomp("COMPATIBILITY_DECOMPOSED_KV", "COMPATIBILITY_DECOMPOSED_CHARS"))


def vi(n):
    o = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            o.append(b | 0x80)
        else:
            o.append(b)
            return bytes(o)


def zz(n):
    return (n << 1) if n >= 0 else ((-n) << 1) - 1


mk = bytearray(); ml = bytearray(); mf = bytearray(); mr = bytearray()
prev = 0; pt = 0
for c in sorted(M):
    s = M[c]
    mk += vi(c - prev - 1); prev = c
    ml += vi(len(s) - 1)
    mf += vi(zz(s[0] - pt)); pt = s[0]
    for x in s[1:]:
        mr += vi(x)
cc = bytearray()
items = sorted(ccc.items()); i = 0; prev = 0
while i < len(items):
    c, k = items[i]; j = i
    while j + 1 < len(items) and items[j + 1][0] == items[j][0] + 1 and items[j + 1][1] == k:
        j += 1
    cc += vi(c - prev) + bytes([k]) + vi(j - i)
    prev = items[j][0]; i = j + 1
pa = bytearray(); pb = bytearray(); pc = bytearray(); prev = 0
for (a, b), c in sorted(comp.items()):
    pa += vi(a - prev); prev = a
    pb += vi(b)
    pc += vi(zz(c - a))
streams = [mk, ml, mf, mr, cc, pa, pb, pc]
out = bytearray()
for s in streams:
    out += vi(len(s))
for s in streams:
    out += s
dst = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "lang0", "src", "nfkc.bin")
open(dst, "wb").write(out)
print("wrote nfkc.bin", len(out), "bytes;", len(M), "maps,", len(ccc), "classes,", len(comp), "pairs")
