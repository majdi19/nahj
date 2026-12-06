#!/usr/bin/env python3
"""فحص أمثلة النافذة: بيبني، وبيشغّل على سطح مكتب مخفي، وبيقارن صور المخزن الخلفي.

  timeout 600 python -X utf8 افحص.py
      [--out build/window-demos] [--حدّث] [--قياس-بس] [--صور مجلد]

السلامة (من «فحوص-نوافذ/شغّل_فحص.py»، بنستعملها متل ما هي):
  سطح مكتب منفصل، فحص إنه الابن مش على «Default» قبل أي نافذة، NAHJ_TEST=1، مهلة وJob object لكل تشغيل،
  تعداد نوافذ «Default» طول التشغيل وقبل وبعد، والإدخال بـPostMessageW بس. ولا قتل بالاسم.
"""
import argparse
import datetime
import hashlib
import json
import math
import os
import re
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
NAHJ = os.path.dirname(os.path.dirname(HERE))
SUITE = os.path.join(NAHJ, "فحوص-نوافذ")
sys.path.insert(0, SUITE)
sys.dont_write_bytecode = True
from importlib import import_module

build = import_module("ابنِ_فحص")
desk = import_module("شغّل_فحص")
check = desk.check
EXPECTED = os.path.join(HERE, "متوقع.json")
SEED = os.path.join(NAHJ, "بذرة_x64", "نهج_x64.exe")

MOVE, DOWN, UP, KEY, CLOSE = 512, 513, 514, 256, 16
KEY_UP = 257
TAB = 9
FIXED_LINE = "ليكن وقت_ثابت = قائمة فارغة"
FIXED_TIME = "ليكن وقت_ثابت = قائمة 10 و 8 و 42"
BACK, ENTER, SPACE, LEFT, UP_KEY, RIGHT, DOWN_KEY = 8, 13, 32, 37, 38, 39, 40


# ===================== البناء =====================

def build_all(out, bench_only):
    exe = os.path.join(out, "exe")
    os.makedirs(exe, exist_ok=True)
    folder = os.path.join(out, "realdir")
    build.copy_sources(NAHJ, folder)
    fresh = os.path.join(out, "nahjc-fresh.exe")
    build.build_compiler(SEED, folder, fresh)
    with open(fresh, "rb") as a, open(SEED, "rb") as b:
        same = a.read() == b.read()
    check(same, "البذرة مبنية من المصادر الحالية (مكتبة «نافذة» ومعها)")
    testdir = os.path.join(out, "testdir")
    build.copy_sources(NAHJ, testdir)
    build.patch_sources(testdir)
    tester = os.path.join(out, "nahjc-test.exe")
    build.build_compiler(SEED, testdir, tester)
    jobs = [(tester, "قياس-1000-مستطيل", "قياس")]
    if not bench_only:
        jobs += [(SEED, "رسّام", "رسّام"), (SEED, "كرة-ومضرب", "كرة"), (SEED, "زخرفة-نجوم", "زخرفة"),
                 (SEED, "ساعة", "ساعة"), (SEED, "لقط-النجوم", "نجوم"),
                 (SEED, "../../../editor/test/x64-games/الأفعى-بنافذة", "أفعى")]
    for compiler, source, name in jobs:
        target = os.path.join(exe, name + ".exe")
        if os.path.exists(target):
            os.remove(target)
        build.run([compiler, os.path.join(HERE, source + ".nahj"), target])
        print("  انبنى", name, os.path.getsize(target))
    if not bench_only:
        # الساعة بوقت ثابت: نسخة مؤقتة، السطر الوحيد المتبدّل «وقت_ثابت»
        fixed = os.path.join(out, "ساعة-ثابتة.nahj")
        build.write(fixed, build.replace_once(build.read(os.path.join(HERE, "ساعة.nahj")), FIXED_LINE, FIXED_TIME,
                                              "وقت ثابت"))
        build.run([SEED, fixed, os.path.join(exe, "ساعة-ثابتة.exe")])
        probe = os.path.join(out, "وقت.nahj")
        build.write(probe, TIME_PROBE)
        build.run([SEED, probe, os.path.join(exe, "وقت.exe")])


# ===================== الإدخال =====================

def post(hwnd, message, wparam=0, lparam=0):
    if not desk.PostMessageW(hwnd, message, wparam, lparam):
        raise RuntimeError("PostMessageW")


def at(x, y):
    return (y << 16) | x


def click(hwnd, x, y):
    post(hwnd, DOWN, 1, at(x, y))
    post(hwnd, UP, 0, at(x, y))


def drag(hwnd, points):
    post(hwnd, DOWN, 1, at(*points[0]))
    for p in points[1:]:
        post(hwnd, MOVE, 1, at(*p))
    post(hwnd, UP, 0, at(*points[-1]))


def wait_file(path, size, seconds=10.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if os.path.exists(path) and os.path.getsize(path) == size:
            time.sleep(0.1)
            return True
        time.sleep(0.02)
    return False


class Bmp:
    def __init__(self, path):
        with open(path, "rb") as f:
            self.data = f.read()
        self.width = struct.unpack_from("<i", self.data, 18)[0]
        self.height = -struct.unpack_from("<i", self.data, 22)[0]
        self.sha = hashlib.sha256(self.data).hexdigest()

    def pixel(self, x, y):
        """(أحمر، أخضر، أزرق)"""
        i = 54 + (y * self.width + x) * 4
        return (self.data[i + 2], self.data[i + 1], self.data[i])

    def count(self, box, color):
        x0, y0, x1, y1 = box
        return sum(self.pixel(x, y) == color for y in range(y0, y1) for x in range(x0, x1))


def run_demo(d, out, name, width, height, steps, saved, program=None):
    """بيشغّل المثال، بينفّذ الخطوات، وبيسكّره بـWM_CLOSE. «saved»: اسم ملف الصورة اللي البرنامج بيحفظه."""
    runs = os.path.join(out, "run")
    os.makedirs(runs, exist_ok=True)
    target = os.path.join(runs, saved)
    if os.path.exists(target):
        os.remove(target)
    shots = {}
    size = 54 + width * height * 4

    def drive(_, pi):
        hwnd = desk.find_window(d, pi.pid)
        if not check(bool(hwnd), name + ": النافذة ظاهرة على السطح المخفي"):
            return
        desk.describe(name, hwnd)
        time.sleep(0.3)

        def snap(tag):
            if not check(wait_file(target, size), "%s: انحفظت الصورة «%s»" % (name, tag)):
                return
            os.replace(target, os.path.join(runs, "%s-%s.bmp" % (name, tag)))
            shots[tag] = Bmp(os.path.join(runs, "%s-%s.bmp" % (name, tag)))

        steps(hwnd, snap, pi)
        post(hwnd, CLOSE)

    rc, so, se = desk.run(d, out, name, '"%s"' % os.path.join(out, "exe", (program or name) + ".exe"), drive=drive,
                          timeout=40)
    check(rc == 0 and not se.strip(), name + ": خروج 0 بعد WM_CLOSE", "rc %s %s %s" % (rc, so.strip(), se.strip()))
    seen = desk.seen.get(name)
    check(bool(seen) and seen[1:] == (width, height), name + ": حجم الداخل", str(seen))
    return shots


# ===================== خطوات كل مثال =====================

def paint_steps(hwnd, snap, pi):
    post(hwnd, KEY, ENTER)
    snap("فاضية")
    click(hwnd, 830, 97)  # أحمر
    drag(hwnd, [(80, 90), (140, 150), (220, 130), (300, 220), (380, 110), (460, 190)])
    click(hwnd, 830, 237)  # أزرق
    click(hwnd, 754, 440)  # قلم عريض
    drag(hwnd, [(100, 320), (200, 280), (300, 340), (400, 290), (520, 360)])
    # حركة بلا زر مضغوط: ما لازم ترسم
    post(hwnd, MOVE, 0, at(100, 500))
    post(hwnd, MOVE, 0, at(600, 500))
    click(hwnd, 830, 202)  # أخضر
    drag(hwnd, [(560, 80), (660, 80), (660, 200), (560, 200), (560, 80)])
    post(hwnd, KEY, ENTER)
    snap("رسمة")
    click(hwnd, 800, 523)  # امسح اللوحة
    post(hwnd, KEY, ENTER)
    snap("مسح")


def game_steps(hwnd, snap, pi):
    post(hwnd, KEY, ENTER)
    snap("بداية")
    for _ in range(6):
        post(hwnd, KEY, LEFT)
    post(hwnd, KEY, BACK)  # لعبة جديدة
    post(hwnd, KEY, RIGHT)
    for _ in range(150):
        post(hwnd, KEY, UP_KEY)  # خطوة خطوة
    post(hwnd, KEY, ENTER)
    snap("بعد-150-خطوة")
    post(hwnd, KEY, SPACE)  # تشغيل حر
    before, start = desk.cpu_ms(pi.hp), time.monotonic()
    time.sleep(1.5)
    desk.seen["cpu-game"] = (desk.cpu_ms(pi.hp) - before, (time.monotonic() - start) * 1000)
    post(hwnd, MOVE, 0, at(100, 440))
    post(hwnd, KEY, SPACE)
    post(hwnd, KEY, ENTER)
    snap("لعب-حر")


def pattern_steps(hwnd, snap, pi):
    post(hwnd, KEY, SPACE)  # وقّف
    post(hwnd, KEY, BACK)   # من الأول
    post(hwnd, KEY, ENTER)
    snap("إطار-0")
    for _ in range(40):
        post(hwnd, KEY, RIGHT)
    post(hwnd, KEY, ENTER)
    snap("إطار-40")
    post(hwnd, KEY, SPACE)
    before, start = desk.cpu_ms(pi.hp), time.monotonic()
    time.sleep(1.5)
    desk.seen["cpu-pattern"] = (desk.cpu_ms(pi.hp) - before, (time.monotonic() - start) * 1000)


def press(hwnd, vk):
    """ضغطة كاملة: نزول المفتاح ورفعه، بنفس شكل lParam اللي بيبعته ويندوز."""
    post(hwnd, KEY, vk, 1)
    post(hwnd, KEY_UP, vk, 0xC0000001)


def paddle_steps(hwnd, snap, pi):
    press(hwnd, ENTER)
    snap("وسط")
    for _ in range(3):
        press(hwnd, RIGHT)
    press(hwnd, ENTER)
    snap("يمين")
    for _ in range(5):
        press(hwnd, LEFT)
    press(hwnd, ENTER)
    snap("يسار")
    for _ in range(20):
        press(hwnd, LEFT)
    press(hwnd, ENTER)
    snap("الحيط")


def stars_steps(hwnd, snap, pi):
    press(hwnd, ENTER)
    snap("بداية")
    for _ in range(40):
        press(hwnd, UP_KEY)  # خطوة خطوة: الكرة بتوصل للنجمة الأولى
    press(hwnd, ENTER)
    snap("لقطة-نجمة")
    for _ in range(6):
        press(hwnd, RIGHT)  # المضرب لتحت الكرة
    for _ in range(80):
        press(hwnd, UP_KEY)
    press(hwnd, ENTER)
    snap("ضربة")
    for _ in range(400):
        press(hwnd, UP_KEY)  # بلا تحريك: بتوقع
    press(hwnd, ENTER)
    snap("وقعت")
    press(hwnd, BACK)
    press(hwnd, ENTER)
    snap("من-جديد")
    press(hwnd, SPACE)  # تشغيل حر
    before, start = desk.cpu_ms(pi.hp), time.monotonic()
    time.sleep(1.5)
    desk.seen["cpu-stars"] = (desk.cpu_ms(pi.hp) - before, (time.monotonic() - start) * 1000)
    press(hwnd, SPACE)
    press(hwnd, ENTER)
    snap("لعب-حر")


def stars_checks(shots):
    if not all(t in shots for t in ("بداية", "لقطة-نجمة", "ضربة", "وقعت", "من-جديد", "لعب-حر")):
        return
    first, got, hit, fell, again, free = (shots[t] for t in
                                          ("بداية", "لقطة-نجمة", "ضربة", "وقعت", "من-جديد", "لعب-حر"))
    gold, ball = (255, 215, 0), (255, 165, 0)
    check(first.pixel(416, 154) == gold and got.pixel(180, 200) == gold, "نجوم: انلقطت الأولى وطلعت التانية")
    check(again.sha == first.sha, "نجوم: «مسح» بيرجّع نفس صورة البداية بالضبط")
    # المضرب راح لـ560، والكرة ارتدت عنه: بعد 80 خطوة طالعة، والمحاولات لسا 3 (البصمة بتثبّت النقاط)
    check(hit.pixel(560, 446) == (64, 224, 208) and hit.pixel(608, 331) == ball, "نجوم: المضرب رد الكرة")
    check(all(fell.pixel(x, y) != ball for x in range(0, 640, 3) for y in range(360, 480, 3)),
          "نجوم: بلا مضرب تحتها الكرة بتوقع")
    check(free.sha != again.sha, "نجوم: اللعب الحر بيحرّك الصورة")
    # حواف ناعمة: ألوان وسط على محيط الكرة (لا برتقالي صافي ولا خلفية)
    background = (16, 18, 44)
    mixed = sum(first.pixel(x, y) not in (ball, background) and first.pixel(x, y)[0] > 40
                and y < 436 for x in range(308, 333) for y in range(418, 436))
    check(mixed >= 8, "نجوم: حافة الكرة ناعمة", "%d بكسل وسط" % mixed)


def paddle_checks(shots):
    # المضرب: 100×12 أبيض عند ص = 440، وكل ضغطة سهم 24 بكسل، ومحصور بين 0 و540
    for tag, left in (("وسط", 270), ("يمين", 342), ("يسار", 222), ("الحيط", 0)):
        shot = shots.get(tag)
        if not shot:
            continue
        white = [x for x in range(640) if shot.pixel(x, 446) == WHITE]
        got = (white[0], white[-1], len(white)) if white else None
        check(got == (left, left + 99, 100), "مضرب «%s»: من %d لـ%d" % (tag, left, left + 99), str(got))


def clock_fixed_steps(hwnd, snap, pi):
    press(hwnd, ENTER)
    snap("10-08-42")


def clock_live_steps(hwnd, snap, pi):
    press(hwnd, ENTER)
    snap("أول")
    before, start = desk.cpu_ms(pi.hp), time.monotonic()
    time.sleep(1.6)
    desk.seen["cpu-clock"] = (desk.cpu_ms(pi.hp) - before, (time.monotonic() - start) * 1000)
    press(hwnd, ENTER)
    snap("بعدها")


def hand_point(index, length):
    angle = math.radians(index * 6)
    return int(round(240 + length * math.sin(angle))), int(round(240 - length * math.cos(angle)))


def near(shot, point, color, reach=2):
    x, y = point
    return any(shot.pixel(x + i, y + j) == color for i in range(-reach, reach + 1) for j in range(-reach, reach + 1))


NAVY, FACE = (0, 0, 128), (255, 255, 255)


def clock_checks(shots):
    shot = shots.get("10-08-42")
    if not shot:
        return
    # 10:08:42: عقرب الساعات خانة 50 (10×5 + 8//12)، الدقائق 8، الثواني 42
    check(near(shot, hand_point(50, 80), NAVY), "ساعة: عقرب الساعات باتجاه الـ10")
    check(near(shot, hand_point(8, 125), NAVY), "ساعة: عقرب الدقائق على 8 دقايق")
    check(near(shot, hand_point(42, 130), RED), "ساعة: عقرب الثواني على 42")
    check(not near(shot, hand_point(12, 130), RED, 6), "ساعة: ما في عقرب ثواني باتجاه تاني")
    check(near(shot, hand_point(20, 100), FACE), "ساعة: الوجه أبيض وين ما في عقرب")


def clock_live_checks(shots):
    first, later = shots.get("أول"), shots.get("بعدها")
    if first and later:
        check(first.sha != later.sha, "ساعة بوقت الجهاز: الصورة بتتغيّر مع الوقت")


# بلا نافذة: الوقت الحقيقي من ويندوز
TIME_PROBE = """استخدم نافذة
ليكن و1 = الوقت_المحلي
اطبع "محلي {ساعة_الوقت و1} {دقيقة_الوقت و1} {ثانية_الوقت و1} {عنصر 4 من و1}"
ليكن قبل = الوقت_بالمللي
انتظر 300
اطبع "مدة {(الوقت_بالمللي) - قبل}"
قبل = الوقت_بالمللي
انتظر -1
انتظر 0
اطبع "سالب {(الوقت_بالمللي) - قبل}"
ليكن و2 = الوقت_المحلي
اطبع "محلي2 {ساعة_الوقت و2} {دقيقة_الوقت و2} {ثانية_الوقت و2} {عنصر 4 من و2}"
"""


def time_checks(d, out):
    start = datetime.datetime.now()
    rc, so, se = desk.run(d, out, "وقت", '"%s"' % os.path.join(out, "exe", "وقت.exe"), timeout=30)
    end = datetime.datetime.now()
    values = {l.split()[0]: [int(v) for v in l.split()[1:]] for l in so.split("\n") if l.strip()}
    if not check(rc == 0 and not se.strip() and {"محلي", "مدة", "سالب", "محلي2"} <= set(values),
                 "برنامج الوقت خلص", "rc %s %s %s" % (rc, so.strip(), se.strip())):
        return

    def seconds(v):
        return v[0] * 3600 + v[1] * 60 + v[2] + v[3] / 1000

    day = 24 * 3600
    for tag in ("محلي", "محلي2"):
        late = (seconds(values[tag]) - seconds([start.hour, start.minute, start.second,
                                                 start.microsecond // 1000])) % day
        check(late < (end - start).total_seconds() + 0.1 or late > day - 0.1,
              "«الوقت_المحلي» = ساعة الجهاز (%s)" % tag, "%s | بايثون %s" % (values[tag], start.time()))
    check(280 <= values["مدة"][0] <= 600, "«انتظر 300» بتاخد حوالي 300 م.ث", str(values["مدة"]))
    check(0 <= values["سالب"][0] < 100, "«انتظر -1» ما بتعلّق", str(values["سالب"]))


def doc_programs(name):
    """كتل الكود بملف الشرح: ```nahj أو ``` بلا لغة. ```text مش كود."""
    text = build.read(os.path.join(os.path.dirname(HERE), name))
    return [body for lang, body in re.findall(r"^```(\w*)\n(.*?)^```$", text, re.M | re.S) if lang in ("", "nahj")]


def lesson_checks():
    """قطع الكود بدرس اللعبة لازم تكون من اللعبة بالحرف."""
    game = build.read(os.path.join(HERE, "لقط-النجوم.nahj")).replace("\r\n", "\n")
    pieces = doc_programs("درس-لقط-النجوم.md")
    check(len(pieces) >= 4 and all(p.replace("\r\n", "\n") in game for p in pieces),
          "درس اللعبة: كل قطعة كود موجودة باللعبة", str([p in game for p in pieces]))


def doc_checks(d, out):
    folder = os.path.join(out, "docs")
    os.makedirs(folder, exist_ok=True)
    tutorial = doc_programs("أول-نافذة.md")
    check(len(tutorial) == 4 and tutorial[-1] == build.read(os.path.join(HERE, "ساعة.nahj")),
          "الدرس: 4 أمثلة وآخرها «ساعة.nahj» بالحرف", str(len(tutorial)))
    guide = doc_programs("دليل-نافذة.md")
    check(len(guide) == 3, "الدليل: تلات أمثلة", str(len(guide)))
    for prefix, programs in (("درس", tutorial), ("دليل", guide)):
        for number, text in enumerate(programs, 1):
            name = "%s-%d" % (prefix, number)
            source, target = os.path.join(folder, name + ".nahj"), os.path.join(folder, name + ".exe")
            if os.path.exists(target):
                os.remove(target)
            build.write(source, text)
            r = subprocess.run([SEED, source, target], capture_output=True, timeout=200, stdin=subprocess.DEVNULL)
            if not check(r.returncode == 0 and os.path.exists(target), name + ": بينترجم",
                         (r.stdout + r.stderr).decode("utf-8", "replace")[:300]):
                continue
            alive = []

            def drive(_, pi):
                hwnd = desk.find_window(d, pi.pid)
                if not hwnd:
                    return
                time.sleep(0.5)
                alive.append(hwnd)
                post(hwnd, CLOSE)

            rc, so, se = desk.run(d, out, name, '"%s"' % target, drive=drive, timeout=30)
            check(bool(alive) and rc == 0 and not se.strip(), name + ": بيفتح نافذة وبيتسكّر بخروج 0",
                  "rc %s %s %s" % (rc, so.strip()[:200], se.strip()[:200]))


WHITE, RED, BLUE, GREEN = (255, 255, 255), (255, 0, 0), (0, 0, 255), (0, 255, 0)


def paint_checks(shots):
    empty, drawn, cleared = shots.get("فاضية"), shots.get("رسمة"), shots.get("مسح")
    if not (empty and drawn and cleared):
        return
    canvas = (0, 0, 720, 600)
    check(empty.count(canvas, WHITE) == 720 * 600, "رسّام: اللوحة بالأول بيضا")
    for color, name in ((RED, "أحمر"), (BLUE, "أزرق"), (GREEN, "أخضر")):
        n = drawn.count(canvas, color)
        check(n > 500, "رسّام: السحب رسم باللون ال" + name, "%d بكسل" % n)
    check(drawn.pixel(80, 90) == RED and drawn.pixel(110, 120) == RED, "رسّام: الخط متصل بين نقاط السحب")
    check(drawn.pixel(350, 500) == WHITE, "رسّام: الحركة بلا ضغط ما بترسم")
    check(cleared.count(canvas, WHITE) == 720 * 600, "رسّام: «امسح اللوحة» بترجّعها بيضا")


def game_checks(shots):
    first, stepped, free = shots.get("بداية"), shots.get("بعد-150-خطوة"), shots.get("لعب-حر")
    if not (first and stepped and free):
        return
    check(first.sha != stepped.sha and stepped.sha != free.sha, "كرة: الصورة بتتغيّر مع اللعب")
    area = (0, 60, 640, 210)
    background = first.pixel(5, 250)
    a, b = first.count(area, background), stepped.count(area, background)
    check(b > a, "كرة: في طوب انكسر بعد 150 خطوة", "خلفية %d ← %d" % (a, b))


def pattern_checks(shots):
    zero, later = shots.get("إطار-0"), shots.get("إطار-40")
    if not (zero and later):
        return
    check(zero.sha != later.sha, "زخرفة: الإطار 40 غير الإطار 0")


def snake_steps(hwnd, snap, pi):
    press(hwnd, ENTER)
    snap("بداية")
    for _ in range(14):
        press(hwnd, TAB)  # خطوة خطوة: الطعام الأول ثابت على بعد 14 خطوة
    press(hwnd, ENTER)
    snap("أكلت")
    press(hwnd, BACK)
    press(hwnd, ENTER)
    snap("من-جديد")
    press(hwnd, UP_KEY)
    for _ in range(11):
        press(hwnd, TAB)  # الخطوة الحادية عشرة تصطدم بالجدار
    press(hwnd, ENTER)
    snap("اصطدام")


def snake_checks(shots):
    if not all(t in shots for t in ("بداية", "أكلت", "من-جديد", "اصطدام")):
        return
    first, ate, again, lost = (shots[t] for t in ("بداية", "أكلت", "من-جديد", "اصطدام"))

    def cell(shot, row, col):
        return shot.pixel(30 + (col - 1) * 20, 58 + (row - 1) * 20)

    head, body, empty = (144, 238, 144), GREEN, (0, 0, 0)
    check(cell(first, 11, 8) == head and cell(first, 11, 6) == body and cell(first, 11, 22) == RED,
          "أفعى: البداية: ثلاث خانات والطعام")
    check(cell(ate, 11, 22) == head and cell(ate, 11, 19) == body and cell(ate, 11, 18) == empty,
          "أفعى: أكلت فصارت أربع خانات")
    check(again.sha == first.sha, "أفعى: «مسح» يرجّع صورة البداية")
    check(cell(lost, 1, 8) == head and lost.sha != again.sha, "أفعى: وقفت عند الجدار")


DEMOS = (("رسّام", 900, 600, paint_steps, paint_checks, "لوحتي.bmp"),
         ("كرة", 640, 480, game_steps, game_checks, "لعبة-الكرة.bmp"),
         ("زخرفة", 640, 640, pattern_steps, pattern_checks, "زخرفتي.bmp"),
         ("مضرب", 640, 480, paddle_steps, paddle_checks, "لعبة-الكرة.bmp"),
         ("نجوم", 640, 480, stars_steps, stars_checks, "لقط-النجوم.bmp"),
         ("ساعة-ثابتة", 480, 540, clock_fixed_steps, clock_checks, "الساعة.bmp"),
         ("ساعة", 480, 540, clock_live_steps, clock_live_checks, "الساعة.bmp"),
         ("أفعى", 640, 480, snake_steps, snake_checks, "الأفعى.bmp"))
PROGRAMS = {"مضرب": "كرة"}  # نفس exe بسيناريو تاني
# اللقطات اللي لازم تطلع بايت ببايت كل مرة (اللعب الحر بيعتمد على التوقيت)
STABLE = {"رسّام": ("فاضية", "رسمة", "مسح"), "كرة": ("بداية", "بعد-150-خطوة"), "زخرفة": ("إطار-0", "إطار-40"),
          "مضرب": ("وسط", "يمين", "يسار", "الحيط"), "ساعة-ثابتة": ("10-08-42",), "ساعة": (),
          "نجوم": ("بداية", "لقطة-نجمة", "ضربة", "وقعت", "من-جديد"),
          "أفعى": ("بداية", "من-جديد", "اصطدام")}
PICTURES = {"رسّام": "رسمة", "كرة": "بعد-150-خطوة", "زخرفة": "إطار-40", "ساعة-ثابتة": "10-08-42", "نجوم": "لقطة-نجمة", "أفعى": "أكلت"}
PICTURE_NAMES = {"ساعة-ثابتة": "ساعة"}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", default=os.environ.get("NAHJ_BUILD_ROOT", "build") + '/window-demos')
    p.add_argument("--حدّث", dest="update", action="store_true")
    p.add_argument("--قياس-بس", dest="bench_only", action="store_true")
    p.add_argument("--صور", dest="pictures")
    a = p.parse_args()
    out = os.path.abspath(a.out)
    build_all(out, a.bench_only)

    d = desk.Desktops()
    before = desk.windows_of(d.default)
    ours_before = desk.ours_on_default(d.default)
    print("سطح مكتب الفحص:", d.name, "| نوافذ على Default قبل:", len(before), "| منها نهج:", len(ours_before))
    check(len(before) > 0 and not ours_before, "ما في نافذة نهج على Default قبل الفحص")
    probe = ("import ctypes as c;u=c.windll.user32;k=c.windll.kernel32;u.GetThreadDesktop.restype=c.c_void_p;"
             "h=u.GetThreadDesktop(k.GetCurrentThreadId());b=c.create_unicode_buffer(256);"
             "u.GetUserObjectInformationW(c.c_void_p(h),2,b,512,None);print(b.value)")
    rc, so, se = desk.run(d, out, "مسبار", '"%s" -I -c "%s"' % (sys.executable, probe))
    if not check(rc == 0 and so.strip() == d.name and d.name != "Default", "مسبار: الابن مش على Default", repr(so)):
        raise SystemExit("وقّفت قبل أي نافذة")

    print("== قياس 1000 مستطيل بالإطار ==")
    rc, so, se = desk.run(d, out, "قياس", '"%s"' % os.path.join(out, "exe", "قياس.exe"), timeout=90)
    values = dict(line.split(" ", 1) for line in so.split("\n") if " " in line)
    if check(rc == 0 and "إطار_بالثانية" in values, "القياس خلص", "rc %s %s" % (rc, se.strip())):
        frames = int(values["إطارات"])
        print("  %s إطار/ثانية | رسم %.2f م.ث | عرض %.2f م.ث بالإطار | نسخ BitBlt: %s" % (
            values["إطار_بالثانية"], int(values["ميكرو_الرسم"]) / frames / 1000,
            int(values["ميكرو_العرض"]) / frames / 1000, values["نسخ"]))
        check(int(values["إطار_بالثانية"]) >= 60, "1000 مستطيل: 60 إطار/ثانية أو أكتر")
        check(int(values["نسخ"]) >= frames, "كل إطار انعرض فعلًا (BitBlt)", values["نسخ"])

    if not a.bench_only:
        expected = {}
        if os.path.exists(EXPECTED):
            with open(EXPECTED, encoding="utf-8") as f:
                expected = json.load(f)
        got = {}
        for name, width, height, steps, checks, saved in DEMOS:
            print("==", name, "==")
            shots = run_demo(d, out, name, width, height, steps, saved, PROGRAMS.get(name))
            checks(shots)
            for tag in STABLE[name]:
                if tag not in shots:
                    continue
                key = "%s/%s" % (name, tag)
                got[key] = shots[tag].sha
                if not a.update:
                    check(expected.get(key) == shots[tag].sha, "بصمة " + key, shots[tag].sha[:16])
            if a.pictures and PICTURES.get(name) in shots:
                from PIL import Image
                os.makedirs(a.pictures, exist_ok=True)
                path = os.path.join(a.pictures, "نافذة-%s.png" % PICTURE_NAMES.get(name, name))
                Image.open(os.path.join(out, "run", "%s-%s.bmp" % (name, PICTURES[name]))).convert("RGB").save(path)
                print("  لقطة:", path)
        # الحلقة اللي بتلحق 60 إطار بتنام أغلب الوقت: نواة شبه مليانة يعني ما عم تلحق
        for key, name in (("cpu-game", "كرة"), ("cpu-pattern", "زخرفة"), ("cpu-clock", "ساعة"), ("cpu-stars", "نجوم")):
            if key in desk.seen:
                used, wall = desk.seen[key]
                check(used < 0.6 * wall, name + ": الحركة بتاخد أقل من 60% من نواة",
                      "%.0f م.ث معالج خلال %.0f م.ث" % (used, wall))
        print("== الوقت الحقيقي ==")
        time_checks(d, out)
        print("== أمثلة الشرح ==")
        doc_checks(d, out)
        lesson_checks()
        if a.update and not desk.failures:
            build.write(EXPECTED, json.dumps(got, ensure_ascii=False, indent=1, sort_keys=True) + "\n")
            print("  انكتبت البصمات:", EXPECTED)

    after = desk.ours_on_default(d.default)
    check(not after, "ولا نافذة إلنا على Default بعد الفحص",
          "%d نافذة على Default | عملياتنا: %s" % (len(desk.windows_of(d.default)), " ".join(map(str, desk.all_pids))))
    desk.CloseDesktop(d.hidden)
    desk.CloseDesktop(d.default)
    print("النتيجة:", "نجح كله" if not desk.failures else "سقط %d: %s" % (len(desk.failures), desk.failures))
    return 1 if desk.failures else 0


if __name__ == "__main__":
    sys.exit(main())
