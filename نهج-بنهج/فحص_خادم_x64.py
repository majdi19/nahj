#!/usr/bin/env python3
"""«استخدم خادم» بمترجم x64 مقابل محرك Rust: نفس البرنامج، نفس الطلبات، والردود لازم تكون بايت ببايت.

  python فحص_خادم_x64.py نهج_x64.exe lang0.exe

كل إشي على 127.0.0.1 (منفذ فاضي)، بلا أي شباك. بيوقّف بس العمليات اللي شغّلها هو (بمقابضها).
المحرك: «cargo build --release» بمجلد lang0. حالات المحرك الأصلية: «lang0/tests/web_server.rs».
"""
import io
import json
import os
import queue
import socket
import subprocess
import sys
import tempfile
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

PROGRAM = r'''استخدم خادم

عرّف الرئيسية طلب
    أرجع "أهلا من نهج"

عرّف سلام طلب
    ليكن استعلام = قيمة "الاستعلام" من طلب
    ليكن اسم = قيمة "الاسم" من استعلام
    أرجع "أهلا يا {اسم}"

عرّف بيانات طلب
    ليكن البيانات = قاموس "العدد" هو 3 و "الأسماء" هو "ليلى"
    أرجع قاموس "جيسون" هو البيانات

عرّف سجل طلب
    ليكن جسم = قيمة "الجسم" من طلب
    ليكن ترويسات = قاموس "X-Nahj" هو "yes"
    أرجع قاموس
        "الحالة" هو 201
        "الترويسات" هو ترويسات
        "الجسم" هو "وصل: {جسم}"

عرّف خربان طلب
    ليكن ق = قائمة 1
    أرجع عنصر 5 من ق

عرّف رقمي طلب
    أرجع 5

عرّف اطبعها طلب
    ليكن م = قيمة "الطريقة" من طلب
    ليكن س = قيمة "المسار" من طلب
    اطبع "وصلني {م} {س}"
    أرجع "تمام"

عرّف مرآة طلب
    أرجع قاموس "جيسون" هو طلب

عرّف قسمة طلب
    ليكن صفر_ = 0
    أرجع نص (1 / صفر_)

عرّف مفتاح_ناقص طلب
    أرجع قيمة "ما-في" من طلب

عرّف غوص ن
    أرجع غوص (ن + 1)

عرّف عميق طلب
    أرجع غوص 0

عرّف طباعة_وخطأ طلب
    اطبع "قبل الخطأ"
    ليكن ق = قائمة 1
    أرجع عنصر 9 من ق

عرّف جمع_غلط طلب
    ليكن ق = قيمة "الجسم" من طلب
    أرجع ق + 1

عرّف حالة_غلط طلب
    أرجع قاموس "الحالة" هو 700

عرّف حالة_نص طلب
    أرجع قاموس "الحالة" هو "200"

عرّف ترويسة_غلط طلب
    ليكن ت = قاموس "a b" هو "x"
    أرجع قاموس "الترويسات" هو ت

عرّف ترويسة_سطرين طلب
    ليكن ت = قاموس "a" هو "x\س y"
    أرجع قاموس "الترويسات" هو ت

عرّف ترويسات_قائمة طلب
    أرجع قاموس "الترويسات" هو (قائمة 1)

عرّف الاثنين طلب
    أرجع قاموس "الجسم" هو "x" و "جيسون" هو 1

عرّف مفتاح_غريب طلب
    أرجع قاموس "شي" هو 1

عرّف جسم_عدد طلب
    أرجع قاموس "الجسم" هو 5

عرّف فاضي_ طلب
    أرجع قاموس فارغ

عرّف نوع_خاص طلب
    ليكن ت = قاموس "Content-Type" هو "text/x-nahj" و "Content-Length" هو "999" و "Connection" هو "keep-alive" و "X-A" هو "ب"
    أرجع قاموس "الترويسات" هو ت و "الجسم" هو "نص"

عرّف بلا_محتوى طلب
    أرجع قاموس "الحالة" هو 204

عرّف تحويل_ طلب
    ليكن ت = قاموس "location" هو "/"
    أرجع قاموس "الحالة" هو 302 و "الترويسات" هو ت

عرّف غريبة طلب
    أرجع قاموس "الحالة" هو 599 و "جيسون" هو (قائمة 1 و 2.5 و صح و "سطر\سثاني" و (لا شيء) و (قاموس فارغ) و (قائمة فارغة))

عرّف جيسون_دالة طلب
    أرجع قاموس "جيسون" هو (قائمة (دالة الرئيسية))

عرّف كبير طلب
    ليكن س = "0123456789abcdef"
    كرر 19 مرات
        س = س + س
    أرجع قاموس "الجسم" هو س

عرّف كبير_جيسون طلب
    ليكن س = "0123456789abcdef"
    كرر 17 مرات
        س = س + س
    ليكن ق = قاموس "صورة" هو س
    أرجع قاموس "جيسون" هو ق

عرّف طول_الجسم طلب
    ليكن ج = قيمة "الجسم" من طلب
    أرجع نص (طول ج)

عرّف رد_الجسم طلب
    أرجع قيمة "الجسم" من طلب

ليكن مسارات = قاموس
    "/" هو الرئيسية
    "/سلام" هو سلام
    "/data" هو بيانات
    "POST /log" هو سجل
    "/boom" هو خربان
    "/bad" هو رقمي
    "/seen" هو اطبعها
    "/مرآة" هو مرآة
    "POST /مرآة" هو مرآة
    "PUT /مرآة" هو مرآة
    "/div" هو قسمة
    "/key" هو مفتاح_ناقص
    "/deep" هو عميق
    "/printboom" هو طباعة_وخطأ
    "POST /typ" هو جمع_غلط
    "/s700" هو حالة_غلط
    "/sstr" هو حالة_نص
    "/hbad" هو ترويسة_غلط
    "/hcrlf" هو ترويسة_سطرين
    "/hlist" هو ترويسات_قائمة
    "/both" هو الاثنين
    "/unknownkey" هو مفتاح_غريب
    "/bodyint" هو جسم_عدد
    "/empty" هو فاضي_
    "/ctype" هو نوع_خاص
    "/204" هو بلا_محتوى
    "/302" هو تحويل_
    "/599" هو غريبة
    "/jsonfn" هو جيسون_دالة
    "/big" هو كبير
    "/bigjson" هو كبير_جيسون
    "POST /len" هو طول_الجسم
    "POST /echo" هو رد_الجسم
    "DELETE /only" هو الرئيسية
    "GET /both-ways" هو الرئيسية
    "/both-ways" هو بيانات
اخدم مسارات على 0 من "site"
'''

# «*»، وترتيب «من .. على»، ودالة «يعطي» وجاهزة كقيمة، وبلا مجلد
STAR = r'''استخدم خادم
استخدم جيسون

عرّف كل طلب
    ليكن م = قيمة "الطريقة" من طلب
    ليكن س = قيمة "المسار" من طلب
    أرجع حول (قائمة م و س) من جيسون

عرّف ثابتة طلب
    أرجع "ثابتة"

ليكن مسارات = قاموس
    "*" هو كل
    "/x" هو ثابتة
    "/lambda" هو (ط يعطي "من يعطي")
    "/builtin" هو (دالة نوع_القيمة)
اخدم مسارات على 0
'''

ORDER = r'''استخدم خادم

عرّف الرئيسية طلب
    أرجع "أهلا"

اخدم قاموس "/x" هو الرئيسية من "site" على 0
'''

ERRORS = [
    ('اخدم قاموس "/" هو الرئيسية على {port}', "مشغول"),
    ('اخدم قاموس "/" هو الرئيسية على 70000', "المنفذ"),
    ('اخدم قاموس "/" هو الرئيسية على -1', "المنفذ"),
    ('اخدم قاموس "/" هو الرئيسية على "80"', "المنفذ"),
    ('اخدم قاموس "/" هو 5 على 0', "قيمته دالة"),
    ('اخدم قاموس 1 هو الرئيسية على 0', "قيمته دالة"),
    ('اخدم قاموس "/" هو الرئيسية على 0 من "ما-في"', "مجلد الملفات"),
    ('اخدم قاموس "/" هو الرئيسية على 0 من "site/page.html"', "مجلد الملفات"),
    ('اخدم قاموس "/" هو الرئيسية على 0 من 7', "مجلد (نص)"),
    ('اخدم قائمة 1 على 0', "قاموس"),
]

failures = []
passed = [0]


def check(name, ok, detail=""):
    if ok:
        passed[0] += 1
    else:
        failures.append("%s: %s" % (name, detail))
        print("  سقط  %s  %s" % (name, detail[:400]))


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if isinstance(data, str):
        data = data.encode("utf-8")
    with open(path, "wb") as f:
        f.write(data)


def setup(d):
    write(os.path.join(d, "secret.txt"), "سر")
    write(os.path.join(d, "site", "page.html"), "<p>صفحة</p>")
    write(os.path.join(d, "site", ".hidden"), "مخفي")
    write(os.path.join(d, "site", "sub", "index.html"), "<p>فهرس</p>")
    write(os.path.join(d, "site", "bin.PNG"), bytes(range(256)) * 9000)
    write(os.path.join(d, "site", "a.css"), "p{}")
    write(os.path.join(d, "site", "a.JS"), "1")
    write(os.path.join(d, "site", "a.json"), "{}")
    write(os.path.join(d, "site", "a.txt"), "")
    write(os.path.join(d, "site", "a.svg"), "<svg/>")
    write(os.path.join(d, "site", "a.jpeg"), b"\xff\xd8")
    write(os.path.join(d, "site", "noext"), "x")
    write(os.path.join(d, "site", "ملف عربي.htm"), "عربي")
    os.makedirs(os.path.join(d, "site", "emptydir"), exist_ok=True)


def run(args, cwd, timeout=60):
    p = subprocess.run(args, cwd=cwd, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
    return p.returncode, p.stdout.decode("utf-8", "replace").replace("\r\n", "\n"), p.stderr.decode("utf-8", "replace").replace("\r\n", "\n")


class Server:
    def __init__(self, args, cwd):
        self.errfile = tempfile.TemporaryFile()
        self.child = subprocess.Popen(args, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                      stderr=self.errfile, creationflags=NO_WINDOW)
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        first = self.line(20)
        if first is None or "127.0.0.1:" not in first:
            self.stop()
            raise SystemExit("ما في منفذ بأول سطر: %r %s" % (first, self.stderr()[:500]))
        self.first = first
        self.port = int("".join(c for c in first.split("127.0.0.1:")[1].split()[0] if c.isdigit()))

    def _read(self):
        for raw in iter(self.child.stdout.readline, b""):
            self.lines.put(raw.decode("utf-8", "replace").rstrip("\r\n"))

    def line(self, timeout=5):
        try:
            return self.lines.get(timeout=timeout)
        except queue.Empty:
            return None

    def stderr(self):
        self.errfile.seek(0)
        return self.errfile.read().decode("utf-8", "replace")

    def stop(self):
        if self.child.poll() is None:
            self.child.kill()
        self.child.wait(timeout=10)


def raw(port, data, close_write=False, wait=0.0, then=b""):
    """الرد كله بايتات (أو b"CONNECTION-ERROR")."""
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=15) as s:
            if data:
                s.sendall(data)
            if wait:
                time.sleep(wait)
            if then:
                s.sendall(then)
            if close_write:
                s.shutdown(socket.SHUT_WR)
            out = []
            while True:
                part = s.recv(65536)
                if not part:
                    break
                out.append(part)
            return b"".join(out)
    except OSError as e:
        return b"CONNECTION-ERROR " + type(e).__name__.encode()


def request(method, path, body=b"", headers=()):
    if isinstance(body, str):
        body = body.encode("utf-8")
    head = "%s %s HTTP/1.1\r\nHost: x\r\nContent-Length: %d\r\n" % (method, path, len(body))
    head += "".join(h + "\r\n" for h in headers)
    return head.encode("utf-8") + b"\r\n" + body


def encode(path):
    return "".join(c if ord(c) < 128 and c != " " else "".join("%%%02X" % b for b in c.encode("utf-8")) for c in path)


def status(answer):
    try:
        return int(answer.split(b" ", 2)[1])
    except (IndexError, ValueError):
        return 0


def body_of(answer):
    return answer.partition(b"\r\n\r\n")[2]


def main_cases():
    """(الاسم، البايتات، خيارات، الحالة المتوقعة: 0 = بلا رد)."""
    cases = []

    def add(name, data, want, **kw):
        cases.append((name, data, kw, want))

    def get(path, want, method="GET"):
        add("%s %s" % (method, path), request(method, encode(path)), want)

    get("/", 200)
    get("/سلام?الاسم=ريم+ق", 200)
    add("arabic encoded", request("GET", "/%D8%B3%D9%84%D8%A7%D9%85?%D8%A7%D9%84%D8%A7%D8%B3%D9%85=%D8%B1%D9%8A%D9%85+%D9%82"), 200)
    get("/data", 200)
    add("POST /log", request("POST", "/log", "مرحبا"), 201)
    get("/log", 405)
    add("POST /", request("POST", "/"), 405)
    for p in ["/boom", "/bad", "/boom", "/", "/div", "/key", "/deep", "/", "/deep", "/s700", "/sstr", "/hbad", "/hcrlf", "/hlist", "/both",
              "/unknownkey", "/bodyint", "/jsonfn", "/", "/empty", "/ctype", "/204", "/302", "/599"]:
        want = {"/": 200, "/empty": 200, "/ctype": 200, "/204": 204, "/302": 302, "/599": 599}.get(p, 500)
        get(p, want)
    add("type error", request("POST", "/typ", "نص"), 500)
    get("/page.html", 200)
    get("/sub", 200)
    get("/sub/", 200)
    get("//sub//index.html", 200)
    for p in ["/bin.PNG", "/BIN.png", "/a.css", "/a.JS", "/a.json", "/a.txt", "/a.svg", "/a.jpeg", "/noext", "/ملف عربي.htm", "/PAGE.HTML"]:
        get(p, 200)
    for p in ["/../secret.txt", "/%2e%2e/secret.txt", "/sub/../../secret.txt", "/..%5Csecret.txt", "/.hidden", "/C:/Windows/win.ini", "/nothing",
              "/page.html.", "/page.html%20", "/NUL", "/CON", "/sub/index.html/x", "/emptydir", "/a%00.txt", "/page.html::$DATA", "/*"]:
        add("static no " + p, request("GET", p), 404)
    add("HEAD /", b"HEAD / HTTP/1.1\r\n\r\n", 200)
    get("/page.html", 200, "HEAD")
    get("/nothing", 404, "HEAD")
    get("/boom", 500, "HEAD")
    get("/page.html", 404, "POST")
    get("/only", 405)
    get("/only", 200, "DELETE")
    get("/both-ways", 200)
    get("/both-ways", 200, "HEAD")
    get("/both-ways", 405, "POST")
    add("echo get", request("GET", encode("/مرآة") + "?a=1&b=&c&a=2&&=x&%41=%2B+%+5&d=a=b",
                            headers=["X-Two:  one  ", "x-two: two", "Empty:", "A : b : c", "عربي: قيمة", "X-TAB:\tt\t"]), 200)
    add("echo post", request("POST", encode("/مرآة"), "جسم\r\nسطرين \"و\" \\ \t"), 200)
    add("echo put", request("PUT", encode("/مرآة") + "?" + encode("س=ص"), "x"), 200)
    add("echo head", request("HEAD", encode("/مرآة")), 200)
    add("echo patch", request("PATCH", encode("/مرآة")), 405)
    add("encoded slash", request("GET", "/sub%2Findex.html"), 200)
    add("plus in path", request("GET", "/a+b"), 404)
    add("extra words", b"GET / HTTP/1.1 more words\r\n\r\n", 200)
    add("tabs", b"GET\t/\tHTTP/1.0\r\n\r\n", 200)
    add("lf only", b"GET / HTTP/1.1\nHost: x\n\n", 200)
    add("nonsense", b"nonsense\r\n\r\n", 400)
    add("empty first line", b"\r\n\r\n", 400)
    add("http2", b"GET / HTTP/2.0\r\n\r\n", 400)
    add("no slash", b"GET x HTTP/1.1\r\n\r\n", 400)
    add("header no colon", b"GET / HTTP/1.1\r\nabc\r\n\r\n", 400)
    add("bad percent", b"GET /%zz HTTP/1.1\r\n\r\n", 400)
    add("short percent", b"GET /%4 HTTP/1.1\r\n\r\n", 400)
    add("percent not utf8", b"GET /%ff HTTP/1.1\r\n\r\n", 400)
    add("percent query bad", b"GET /?a=%g1 HTTP/1.1\r\n\r\n", 400)
    add("too large", b"POST /log HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n", 413)
    add("huge length", b"POST /log HTTP/1.1\r\nContent-Length: 99999999999999999999999\r\n\r\n", 400)
    add("length word", b"POST /log HTTP/1.1\r\nContent-Length: abc\r\n\r\n", 400)
    add("length empty", b"POST /log HTTP/1.1\r\nContent-Length:\r\n\r\n", 400)
    add("length minus", b"POST /log HTTP/1.1\r\nContent-Length: -1\r\n\r\n", 400)
    add("length plus", b"POST /log HTTP/1.1\r\nContent-Length: +3\r\n\r\nabc", 201)
    add("length twice", b"POST /log HTTP/1.1\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\nabc", 201)
    add("chunked", b"POST /log HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n", 411)
    add("head too big", ("GET / HTTP/1.1\r\nX: %s\r\n\r\n" % ("a" * 20000)).encode(), 400)
    add("first line too big", ("GET /%s HTTP/1.1\r\n\r\n" % ("a" * 20000)).encode(), 400)
    add("head just fits", ("GET / HTTP/1.1\r\nX: %s\r\n\r\n" % ("a" * (16384 - 23))).encode(), 200)
    # آخر «\r» لحالها عند الحد بتنحسب سطر فاضي
    add("head one over", ("GET / HTTP/1.1\r\nX: %s\r\n\r\n" % ("a" * (16384 - 22))).encode(), 200)
    add("head two over", ("GET / HTTP/1.1\r\nX: %s\r\n\r\n" % ("a" * (16384 - 21))).encode(), 400)
    add("body not utf8", b"POST /log HTTP/1.1\r\nContent-Length: 1\r\n\r\n\xff", 400)
    add("header not utf8", b"GET / HTTP/1.1\r\nX: \xff\r\n\r\n", 400)
    add("first line not utf8", b"GET /\xff HTTP/1.1\r\n\r\n", 0)
    add("body short", b"POST /log HTTP/1.1\r\nContent-Length: 9\r\n\r\nab", 400, close_write=True)
    add("only request line", b"GET / HTTP/1.1\r\n", 400, close_write=True)
    add("partial first line", b"GET / HT", 400, close_write=True)
    add("partial complete first line", b"GET / HTTP/1.1", 400, close_write=True)
    add("silent", b"", 0, close_write=True)
    add("after silent", request("GET", "/"), 200)
    add("body in pieces", b"POST /log HTTP/1.1\r\nContent-Length: 6\r\n\r\nabc", 201, wait=0.3, then=b"def")
    add("head in pieces", b"GET / HT", 200, wait=0.3, then=b"TP/1.1\r\n\r\n")
    add("1MB body", request("POST", "/len", "a" * (1024 * 1024)), 200)
    add("1MB echo arabic", request("POST", "/echo", "ب" * (512 * 1024)), 200)
    add("1MB+1 body", b"POST /len HTTP/1.1\r\nContent-Length: 1048577\r\n\r\n", 413)
    get("/big", 200)
    get("/bigjson", 200)
    add("timeout silent", b"", 0, wait=6.0)
    add("timeout in header", b"GET / HTTP/1.1\r\nX:", 400, wait=6.0)
    add("timeout in body", b"POST /log HTTP/1.1\r\nContent-Length: 5\r\n\r\nab", 400, wait=6.0)
    add("timeout in first line", b"GET / ", 0, wait=6.0)
    add("after timeouts", request("GET", "/"), 200)
    return cases


def compare(name, engine, x64, data, kw, want=None):
    a = raw(engine.port, data, **kw)
    b = raw(x64.port, data, **kw)
    got_a, got_b = status(a), status(b)
    # بلا رد: المحرك بيسكّر، و«reset» أو فاضي حسب اللي ضل بالمقبس
    if want == 0:
        check(name, got_a == 0 and got_b == 0, "محرك %r، x64 %r" % (a[:200], b[:200]))
        return
    same = a == b
    detail = ""
    if not same:
        at = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), min(len(a), len(b)))
        detail = "فرق عند %d (محرك %d بايت، x64 %d): %r مقابل %r" % (at, len(a), len(b), a[max(0, at - 60):at + 120], b[max(0, at - 60):at + 120])
    elif want is not None and got_a != want:
        same, detail = False, "الحالة %d والمتوقعة %d: %r" % (got_a, want, a[:200])
    check(name, same, detail)


def build(compiler, d, name, text):
    write(os.path.join(d, name + ".nahj"), text)
    rc, out, err = run([compiler, name + ".nahj", name + ".exe"], d, 300)
    if rc != 0:
        raise SystemExit("%s ما انترجم: %s" % (name, (out + err).strip()[:800]))
    return os.path.join(d, name + ".exe")


def serve_pair(compiler, engine, tmp, name, program, cases, prepare=setup):
    ed, xd = os.path.join(tmp, name, "engine"), os.path.join(tmp, name, "x64")
    prepare(ed)
    prepare(xd)
    write(os.path.join(ed, "server.nahj"), program)
    exe = build(compiler, xd, "server", program)
    a = b = None
    try:
        a = Server([engine, "server.nahj"], ed)
        # المجلد النسبي من مجلد الـexe، مش مجلد العمل
        b = Server([exe], tmp)
        check(name + ": سطر البدء", a.first.replace(str(a.port), "N") == b.first.replace(str(b.port), "N"), "%r مقابل %r" % (a.first, b.first))
        for title, data, kw, want in cases:
            compare("%s: %s" % (name, title), a, b, data, kw, want)
            check("%s: %s: الخادم عايش" % (name, title), b.child.poll() is None, "رمز %s، %s" % (b.child.poll(), b.stderr()[-600:]))
            if b.child.poll() is not None:
                break
        yield a, b
    finally:
        for s in (a, b):
            if s is not None:
                s.stop()


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler, engine = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    started = time.time()
    with tempfile.TemporaryDirectory(prefix="nahj-server-") as tmp:
        for a, b in serve_pair(compiler, engine, tmp, "main", PROGRAM, main_cases()):
            if b.child.poll() is not None:
                continue
            # اللي بيطبعه المعالج بيبان والخادم شغّال
            for path, wanted in [("/seen", "وصلني GET /seen"), ("/printboom", "قبل الخطأ")]:
                compare("main: " + path, a, b, request("GET", path), {})
                la, lb = a.line(), b.line()
                check("main: ناتج " + path, la == lb == wanted, "%r مقابل %r" % (la, lb))
            err = b.stderr()
            for wanted in ["GET /bad: يجب أن تعيد دالة المسار نصًا أو قاموس رد. أعادت صحيح.", "[X005]", "يجب أن تكون «الحالة»", "ترويسة غير صالحة: «a b»."]:
                check("main: stderr فيه " + wanted, wanted in err, err[-800:])
            # أسطر «METHOD path: السبب» نفسها
            pick = lambda t: [l for l in t.replace("\r\n", "\n").split("\n") if l.startswith(("GET /", "HEAD /", "POST /")) and ": " in l and "/jsonfn" not in l]
            check("main: أسطر أسباب الرد", pick(a.stderr()) == pick(err), "%r مقابل %r" % (pick(a.stderr()), pick(err)))
            # كتير طلبات ورا بعض (ذاكرة وأخطاء متكررة)
            bad = 0
            for i in range(300):
                path = ["/", "/boom", "/data", "/page.html"][i % 4]
                want = 500 if path == "/boom" else 200
                if status(raw(b.port, request("GET", path))) != want:
                    bad += 1
            check("main: 300 طلب", bad == 0 and b.child.poll() is None, "%d غلط" % bad)

        star = []
        for method, path in [("GET", "/"), ("POST", "/abc?q=1"), ("DELETE", "/x"), ("GET", "/x"), ("HEAD", "/zz"), ("GET", "/lambda"), ("GET", "/builtin"),
                             ("GET", "/page.html"), ("POST", "/lambda")]:
            star.append(("%s %s" % (method, path), request(method, path), {}, 200))
        list(serve_pair(compiler, engine, tmp, "star", STAR, star))
        order = [("route", request("GET", "/x"), {}, 200), ("file", request("GET", "/page.html"), {}, 200), ("404", request("GET", "/"), {}, 404)]
        list(serve_pair(compiler, engine, tmp, "order", ORDER, order))

        # الأخطاء قبل ما يسمع
        head = 'استخدم خادم\n\nعرّف الرئيسية طلب\n    أرجع "x"\n\n'
        taken = socket.socket()
        taken.bind(("127.0.0.1", 0))
        taken.listen(1)
        try:
            d = os.path.join(tmp, "errors")
            setup(d)
            for i, (line, wanted) in enumerate(ERRORS):
                program = head + line.format(port=taken.getsockname()[1]) + "\n"
                write(os.path.join(d, "e%d.nahj" % i), program)
                rc, out, err = run([engine, "e%d.nahj" % i], d)
                exe = build(compiler, d, "e%d" % i, program)
                xrc, xout, xerr = run([exe], d, 20)
                check("خطأ: " + line, xrc == rc != 0 and wanted in xerr and wanted in err and xout == out, "محرك %d %r، x64 %d %r" % (rc, err, xrc, xerr))
                first = lambda t: t.split("\n")[0]
                check("خطأ (أول سطر): " + line, first(err) == first(xerr), "%r مقابل %r" % (first(err), first(xerr)))
        finally:
            taken.close()

        # المثال المشحون (ملفات اختبار الخادم): الصفحة، القائمة، الإضافة، الجسم الفاضي
        source = os.path.join(REPO, "lang0", "tests", "fixtures", "web-task-server")
        program = io.open(os.path.join(source, "خادم.nahj"), encoding="utf-8").read().replace("على 8080", "على 0")
        page = open(os.path.join(source, "موقع", "index.html"), "rb").read()
        api = encode("/api/مهام")
        example = [("page", request("GET", "/"), {}, 200), ("list", request("GET", api), {}, 200),
                   ("add", request("POST", api, "نام بكير"), {}, 200), ("list again", request("GET", api), {}, 200),
                   ("empty", request("POST", api, ""), {}, 400)]
        list(serve_pair(compiler, engine, tmp, "example", program, example,
                        prepare=lambda d: write(os.path.join(d, "موقع", "index.html"), page)))
    print("نجح %d، سقط %d (%.0f ثانية)" % (passed[0], len(failures), time.time() - started))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
