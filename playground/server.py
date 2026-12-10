"""Local playground server for lang0 («نهج»). Standard library only.

Serves the page, lists examples, and runs code by calling the lang0 binary
with a time limit. Local only (binds 127.0.0.1).

Run:  python playground/server.py   (default port 8765)
"""

import json
import os
import subprocess
import sys
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CRATE = ROOT.parent / "lang0"
EXAMPLES = ROOT.parent / "أمثلة" / "بداية"
PORT = int(os.environ.get("PORT", "8765"))
TIME_LIMIT = 5  # seconds
MAX_OUTPUT = 100_000  # characters


def find_binary():
    exe = "lang0.exe" if os.name == "nt" else "lang0"
    for profile in ("release", "debug"):
        p = CRATE / "target" / profile / exe
        if p.exists():
            return p
    return None


def run_code(code: str, stdin: str) -> dict:
    binary = find_binary()
    if binary is None:
        return {"ok": False, "stdout": "", "stderr": "ما لقيت برنامج اللغة. ابنيه أول: cargo build", "ms": 0}
    with tempfile.TemporaryDirectory(prefix="lang0-play-") as tmp:
        src = Path(tmp) / "برنامج.nahj"
        src.write_text(code, encoding="utf-8")
        import time

        t0 = time.perf_counter()
        try:
            proc = subprocess.run(
                [str(binary), str(src)],
                input=stdin.encode("utf-8"),
                capture_output=True,
                timeout=TIME_LIMIT,
                cwd=tmp,
            )
        except subprocess.TimeoutExpired:
            return {
                "ok": False,
                "stdout": "",
                "stderr": f"استغرق البرنامج أكثر من {TIME_LIMIT} ثوانٍ فأوقفناه. ربما فيه حلقة لا تنتهي؟",
                "ms": TIME_LIMIT * 1000,
            }
        ms = int((time.perf_counter() - t0) * 1000)
        out = proc.stdout.decode("utf-8", "replace")[:MAX_OUTPUT]
        err = proc.stderr.decode("utf-8", "replace")[:MAX_OUTPUT]
        err = err.replace(str(src), "برنامجك")
        return {"ok": proc.returncode == 0, "stdout": out, "stderr": err, "ms": ms}


def load_examples() -> list:
    items = []
    for f in sorted(EXAMPLES.glob("*.nahj")):
        code = f.read_text(encoding="utf-8")
        title = f.stem.split("-", 1)[-1].replace("-", " ")
        stdin_file = f.with_suffix(".in")
        stdin = stdin_file.read_text(encoding="utf-8") if stdin_file.exists() else ""
        result = run_code(code, stdin)
        items.append({"file": f.name, "title": title, "code": code, "input": stdin, "works": result["ok"]})
    return items


class Handler(BaseHTTPRequestHandler):
    last_ping = None  # time of the last heartbeat from an open page

    def _send(self, status, body: bytes, ctype: str):
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def _json(self, obj, status=200):
        self._send(status, json.dumps(obj, ensure_ascii=False).encode("utf-8"), "application/json; charset=utf-8")

    def do_GET(self):
        if self.path in ("/", "/index.html"):
            self._send(200, (ROOT / "index.html").read_bytes(), "text/html; charset=utf-8")
        elif self.path == "/api/examples":
            self._json(load_examples())
        elif self.path == "/api/ping":
            import time

            Handler.last_ping = time.time()
            self._json({"ok": True})
        elif self.path == "/api/info":
            b = find_binary()
            self._json({"binary": b.name if b else None, "profile": b.parent.name if b else None})
        else:
            self._send(404, b"not found", "text/plain")

    def do_POST(self):
        if self.path != "/api/run":
            self._send(404, b"not found", "text/plain")
            return
        n = int(self.headers.get("Content-Length", "0"))
        if n > 1_000_000:
            self._json({"ok": False, "stdout": "", "stderr": "البرنامج كبير كثير.", "ms": 0}, 413)
            return
        data = json.loads(self.rfile.read(n) or b"{}")
        self._json(run_code(str(data.get("code", "")), str(data.get("input", ""))))

    def log_message(self, fmt, *args):
        sys.stderr.write("[playground] " + (fmt % args) + "\n")


def pick_port() -> int:
    """PORT env wins; otherwise the first free port from 8766 (8765 belongs to another project)."""
    import socket

    if "PORT" in os.environ:
        return PORT
    for p in range(8766, 8800):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(("127.0.0.1", p))
                return p
            except OSError:
                continue
    return 0


if __name__ == "__main__":
    # pythonw has no console: send output to a log file instead.
    if sys.stdout is None or sys.stderr is None:
        log = open(Path(tempfile.gettempdir()) / "lang0-playground.log", "a", encoding="utf-8")
        sys.stdout = sys.stderr = log
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except Exception:
            pass

    launched = "--open" in sys.argv
    server = ThreadingHTTPServer(("127.0.0.1", pick_port()), Handler)
    port = server.server_address[1]
    url = f"http://127.0.0.1:{port}/"
    print(f"الملعب شغّال على {url}", flush=True)

    if launched:
        # Started from the desktop launcher: open the normal browser, and stop
        # by itself once the page has been closed for a while.
        import threading
        import time
        import webbrowser

        threading.Timer(0.5, lambda: webbrowser.open(url)).start()

        def watchdog():
            started = time.time()
            while True:
                time.sleep(5)
                idle = time.time() - (Handler.last_ping or started)
                limit = 30 if Handler.last_ping else 180
                if idle > limit:
                    print("لا توجد صفحة مفتوحة، فتوقف الملعب.", flush=True)
                    server.shutdown()
                    return

        threading.Thread(target=watchdog, daemon=True).start()
    server.serve_forever()
