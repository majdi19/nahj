# Shared helpers for the independent unit-library tests.
import os, subprocess, sys
from decimal import Decimal

sys.stdout.reconfigure(encoding="utf-8")
NAHJ = os.environ["NAHJ"]
PACKS = os.environ["PACKS"]

def lit(x):
    """Plain decimal literal (the language has no exponent notation)."""
    if isinstance(x, int):
        s = str(x)
    else:
        s = format(Decimal(repr(float(x))), "f")
        if "." not in s:
            s += ".0"
    return "(" + s + ")" if s.startswith("-") else s

def run(name, body, timeout=20):
    path = os.path.join(PACKS, name + ".nahj")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("استخدم وحدات\n" + body.rstrip("\n") + "\n")
    try:
        r = subprocess.run([NAHJ, name + ".nahj"], cwd=PACKS, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return -999, "", "TIMEOUT"
    return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")

def unit_error(code, out, err):
    return code not in (0, -999) and any(l.startswith("خطأ وحدات:") for l in (out + "\n" + err).splitlines())

def close(a, b, rel=1e-9, ab=0.0):
    return abs(a - b) <= max(rel * max(abs(a), abs(b)), ab)

def parse_list(s):
    return [float(x) for x in s.strip().strip("[]").split("،")]

class Tally:
    def __init__(self, title):
        self.title, self.n, self.bad = title, 0, []
    def check(self, ok, msg):
        self.n += 1
        if not ok:
            self.bad.append(msg)
    def finish(self, show=40):
        print(f"{self.title}: {self.n - len(self.bad)}/{self.n} passed, {len(self.bad)} failed")
        for m in self.bad[:show]:
            print("  FAIL", m)
        sys.exit(1 if self.bad else 0)
