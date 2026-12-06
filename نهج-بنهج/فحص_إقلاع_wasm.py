#!/usr/bin/env python3
"""الإقلاع على wasm: هل مترجم نهج بيترجم حاله لـwasm وبيطلع نفس الناتج؟

  م1 = «مترجم_wasm.nahj» على المحرك، ومصدره هو نفسه.
  م2 = م1 على node، على نفس المصدر.     م3 = م2 على node.
  المطلوب: م1 = م2 = م3 بايت ببايت. وبعدين الـ25: م2 (على node، بلا المحرك) بيترجم كل برنامج، ولازم ناتجه
  يطابق ناتج المترجم على المحرك بايت ببايت، وتشغيله يطابق المحرك.

  python فحص_إقلاع_wasm.py [--بلا25]
"""
import os
import sys
import tempfile
import time

import مشترك as m
import فحص_wasm_25 as w


def main(argv):
    source = m.read(w.COMPILER)
    with tempfile.TemporaryDirectory() as tmp:
        source_path = os.path.join(tmp, "المصدر.nahj")
        m.write_bytes(source_path, source.encode("utf-8"))
        stages = []
        t = time.perf_counter()
        rc, out, err = w.compile_wasm(source, source, timeout=300)
        print("م1 (على المحرك): رمز %d، %d بايت، %.2f ث" % (rc, len(out), time.perf_counter() - t), flush=True)
        if rc != 0:
            print(err.decode("utf-8", "replace")[:800])
            return 1
        stages.append(out)
        for stage in (2, 3):
            path = os.path.join(tmp, "م%d.nw" % (stage - 1))
            m.write_bytes(path, stages[-1])
            t = time.perf_counter()
            r = w.run_wasm(path, [source_path], timeout=300)
            print("م%d (م%d على node): رمز %d، %d بايت، %.2f ث" % (
                stage, stage - 1, r.returncode, len(r.stdout), time.perf_counter() - t), flush=True)
            if r.returncode != 0:
                print(r.stderr.decode("utf-8", "replace")[:800])
                return 1
            stages.append(r.stdout)
        same = stages[0] == stages[1] == stages[2]
        print("م1 = م2 = م3 بايت ببايت: %s" % ("نعم" if same else "لا"))
        if "--بلا25" in argv:
            return 0 if same else 1

        compiled = os.path.join(tmp, "م2.nw")
        m.write_bytes(compiled, stages[1])
        equal = passed = 0
        names = m.programs_25()
        for rel, path in names:
            text = m.read(path)
            program = os.path.join(tmp, "برنامج.nahj")
            m.write_bytes(program, text.encode("utf-8"))
            rc1, by_engine, _ = w.compile_wasm(text, source)
            r = w.run_wasm(compiled, [program], timeout=120)
            ok_same = rc1 == 0 and r.returncode == 0 and r.stdout == by_engine
            equal += ok_same
            ok = False
            if r.returncode == 0:
                out = os.path.join(tmp, "برنامج.nw")
                m.write_bytes(out, r.stdout)
                got = w.run_wasm(out)
                ok = (got.returncode, got.stdout) == m.run_nahj_file(path)
            passed += ok
            if not (ok and ok_same):
                print("فشل %s متطابق=%s تشغيل=%s %s" % (rel, ok_same, ok, r.stderr.decode("utf-8", "replace")[:300]))
        print("الـ25 بالمترجم المترجَم: تشغيل %d/%d، نفس بايتات المترجم على المحرك %d/%d" % (
            passed, len(names), equal, len(names)))
        return 0 if same and passed == equal == len(names) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
