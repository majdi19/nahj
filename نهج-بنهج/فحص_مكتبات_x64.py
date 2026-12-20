#!/usr/bin/env python3
"""مكتبات «استخدم» بمترجم x64 مقابل محرك Rust.

  python فحص_مكتبات_x64.py مترجم_x64.exe lang0.exe [اسم_مجموعة ...]

الحالات بمجلد «حالات_مكتبات_x64\\»: ملف لكل مكتبة، والحالات مفصولين بسطر «=== الاسم». حالة بتبدأ باسمها
بـ«رفض» لازم المترجم يرفضها (بلا ناتج) ورسالته تحتوي على كل النصوص اللي بعد «|» بالعنوان (مفصولة بـ«|»)،
والنص اللي بيبدأ بـ«!» لازم ما يطلع فيها.
غير هيك: stdout بايت بايت ورمز الخروج نفسهم، وإذا المحرك وقف بخطأ فرمز الخطأ نفسه (ورسالة X026 وX027 للمخازن بالحرف).
سطر «--- ملف اسم.nahj» جوّا الحالة بيبدأ ملف وحدة بيتخزّن جنب البرنامج.
مجموعة «إنترنت» بتشتغل على خادم محلي («خادم_فحص_إنترنت.py»): «__PORT__» بالحالة منفذه، و«__CLOSED__» منفذ ما حدا سامع عليه.
"""
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.append(HERE)
import خادم_فحص_إنترنت as server
CASES = os.path.join(HERE, "حالات_مكتبات_x64")
PACKS = os.path.join(os.path.dirname(HERE), "حزم")


def run(args, cwd, env=None):
    p = subprocess.run(args, cwd=cwd, capture_output=True, timeout=60, env=env, stdin=subprocess.DEVNULL)  # «اسأل» بلا هاد بيستنّى للأبد
    return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace")


def error_of(stderr):
    m = re.search(r"خطأ \[?(X\d+)\]?: ([^\r\n]*)", stderr)
    return (m.group(1), m.group(2).strip()) if m else (None, stderr.strip()[:200])


def cases(path):
    text = io.open(path, encoding="utf-8").read().replace("\r\n", "\n")
    for block in re.split(r"(?m)^=== ", text)[1:]:
        head, _, body = block.partition("\n")
        yield head.strip(), body


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler, engine = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    wanted = sys.argv[3:]
    env = dict(os.environ)
    env.pop("LANG0_SEED", None)
    env.pop("NAHJ_BIDI", None)
    passed = failed = 0
    port, closed = server.start()
    with tempfile.TemporaryDirectory() as tmp:
        number = 0
        for name in sorted(os.listdir(CASES)):
            group = os.path.splitext(name)[0]
            if not name.endswith(".txt") or (wanted and group not in wanted):
                continue
            pack = os.path.join(PACKS, group, group + ".nahj")
            if os.path.isfile(pack):
                local = os.path.join(tmp, "حزم", group)
                os.makedirs(local, exist_ok=True)
                shutil.copy2(pack, local)
            for head, body in cases(os.path.join(CASES, name)):
                number += 1
                src, exe = "c%d.nahj" % number, "c%d.exe" % number
                parts = re.split(r"(?m)^--- ملف (\S+)\n", body)
                body = parts[0].replace("__PORT__", str(port)).replace("__CLOSED__", str(closed))
                for module, text in zip(parts[1::2], parts[2::2]):
                    io.open(os.path.join(tmp, module), "w", encoding="utf-8", newline="\n").write(text)
                io.open(os.path.join(tmp, src), "w", encoding="utf-8", newline="\n").write(body)
                rc, out, err = run([compiler, src, exe], tmp, env)
                label = "%s: %s" % (group, head)
                problem = None
                if head.startswith("رفض"):
                    # بعد أول «|»: نص أو أكتر (مفصولين بـ«|»)، كلهم لازم يكونوا برسالة الرفض
                    needs = [n.strip() for n in head.split("|")[1:]]
                    if rc == 0 or os.path.exists(os.path.join(tmp, exe)):
                        problem = "المترجم ما رفض"
                    elif any((n[1:] in out + err) if n.startswith("!") else (n not in out + err) for n in needs):
                        problem = "رسالة الرفض: " + (out + err).strip()[:300]
                elif rc != 0:
                    problem = "ما انترجم: " + (out + err).strip()[:300]
                else:
                    # «[LANG0_SEED=قيمة]» أو «[NAHJ_BIDI=قيمة]» بالعنوان: متغير البيئة للمحرك وللبرنامج
                    runenv = dict(env, **dict(re.findall(r"\[(LANG0_SEED|NAHJ_BIDI)=([^\]]*)\]", head)))
                    erc, eout, eerr = run([engine, src], tmp, runenv)
                    # مترجم x64 ما بيطبع تنبيهات: تنبيهات المحرك (سطرها وأسطرها المزاحة) برّا المقارنة
                    eerr = re.sub(r"(?m)^تنبيه \[R\d+\].*\n(?:  .*\n)*", "", eerr.replace("\r\n", "\n"))
                    # الإصلاح الجاهز بآخر السطر الأول («؛ اكتب: ...» / «؛ الصيغة: ...») من المحرك فقط؛ مترجم x64 لسا بالنص القديم
                    eerr = re.sub(r"(?m)^(خطأ \[X008\]: [^\n]*?)؛ (?:اكتب|الصيغة|المقبول)[^\n]*$", r"\1.", eerr)
                    if "خطأ [X008]" in eerr:
                        eerr = re.sub(r"(?m)^  مثال: [^\n]*\n?", "", eerr)
                    xrc, xout, xerr = run([os.path.join(tmp, exe)], tmp, runenv)
                    if re.search(r"خطأ \[P\d+\]", eerr):
                        problem = "المحرك نفسه رفض البرنامج: " + eerr.strip()[:200]
                    elif xout != eout:
                        a, b = eout.split("\n"), xout.split("\n")
                        k = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), min(len(a), len(b)))
                        problem = "stdout سطر %d: المحرك %r، x64 %r (%s)" % (k + 1, a[k:k + 1], b[k:k + 1], xerr.strip()[:200])
                    elif xrc != erc:
                        problem = "رمز الخروج: المحرك %d، x64 %d (%s | %s)" % (erc, xrc, eerr.strip()[:200], xerr.strip()[:200])
                    elif erc != 0:
                        ec, xc = error_of(eerr), error_of(xerr)
                        exact = ec[0] == "X026" or (ec[0] == "X027" and group == "ذاكرة")
                        # «محاولة»: الرسالة كلها (مع السطر والعمود والشرح) سطر بسطر
                        if group in ("محاولة", "خطوات", "حروف_الدوال") and eerr.splitlines() != xerr.splitlines():
                            problem = "رسالة الخطأ: المحرك %r، x64 %r" % (eerr[:300], xerr[:300])
                        if (exact and ec != xc) or (xc[0] and ec[0] != xc[0]):
                            problem = "الخطأ: المحرك %r، x64 %r" % (ec, xc)
                if problem:
                    failed += 1
                    print("فشل %s -> %s" % (label, problem))
                else:
                    passed += 1
    print("مكتبات x64: %d نجح، %d فشل" % (passed, failed))
    sys.exit(1 if failed or not passed else 0)


if __name__ == "__main__":
    main()
