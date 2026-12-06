#!/usr/bin/env python3
"""خادم محلي صغير (127.0.0.1 بس) لحالات «إنترنت»: ردوده ثابتة (بلا «Date» ولا «Server») حتى المحرك والمترجم يطبعوا نفس الشي.
بيشتغل بخيط جوّا الفحص، أو لحاله للتجربة: python -I خادم_فحص_إنترنت.py [منفذ]
"""
import socket
import socketserver
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    timeout = 20

    def log_message(self, *args):
        pass

    def answer(self, status, body=b"", headers=(), length=None):
        self.send_response_only(status)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(body) if length is None else length))
        self.send_header("Connection", "close")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)
        self.close_connection = True

    def raw(self, data):
        self.wfile.write(data)
        self.close_connection = True

    def serve(self):
        size = int(self.headers.get("Content-Length") or 0)
        sent = self.rfile.read(size) if size else b""
        path, _, query = self.path.partition("?")
        text = [("Content-Type", "text/plain; charset=utf-8")]
        if path == "/text":
            self.answer(200, "مرحبا من الخادم\n".encode(), text + [("X-A", "1"), ("X-A", " 2 "), ("X-Empty", "")])
        elif path == "/echo":
            lines = [self.command + " " + self.path]
            for name in ("Host", "User-Agent", "X-Key", "X-Arabic", "Content-Type", "Content-Length", "Authorization"):
                for value in self.headers.get_all(name) or []:
                    # الترويسات بتنقرا latin-1: منطبع بايتاتها
                    value = value.encode("latin-1").hex() if name == "X-Arabic" else value
                    if name == "Host":
                        value = value.split(":")[0]
                    lines.append(name + ": " + value)
            lines.append("body %d:" % len(sent))
            self.answer(200, ("\n".join(lines) + "\n").encode() + sent, text)
        elif path == "/missing":
            self.answer(404, b"no", text)
        elif path == "/broken":
            self.answer(500, b"boom", text)
        elif path == "/moved":
            self.answer(302, b"", [("Location", "/text")])
        elif path == "/again":
            self.answer(307, b"", [("Location", "/echo?after=307")])
        elif path == "/loop":
            self.answer(302, b"", [("Location", "/loop")])
        elif path == "/empty":
            self.answer(204)
        elif path == "/bom":
            self.answer(200, b"\xef\xbb\xbf\xef\xbb\xbfbom", text)
        elif path == "/binary":
            self.answer(200, b"\xff\xfe\x00\x01")
        elif path == "/surrogate":
            self.answer(200, b"a\xed\xa0\x80b")
        elif path == "/overlong":
            self.answer(200, b"a\xc0\xafb")
        elif path == "/nul":
            self.answer(200, b"a\x00b", text)
        elif path == "/json":
            self.answer(200, '{"name": "نهج", "stars": 5, "tags": ["a", "ب"], "ok": true, "none": null, "pi": 3.5}'.encode(), [("Content-Type", "application/json")])
        elif path == "/big":
            n = int(query or 0)
            line = "سطر من الرد 0123456789\n".encode()
            self.answer(200, (line * (n // len(line) + 1))[:n - n % len(line)], text)
        elif path == "/bytes":
            self.answer(200, b"x" * int(query or 0), text)
        elif path == "/cut":
            self.answer(200, b"half", text, length=50)
        elif path == "/slow":
            time.sleep(float(query or 3))
            self.answer(200, b"late", text)
        elif path == "/silent":
            time.sleep(float(query or 3))
            self.close_connection = True
        elif path == "/drip":
            self.raw(b"HTTP/1.1 200 OK\r\nContent-Length: 40\r\nConnection: close\r\n\r\n")
            for _ in range(40):
                time.sleep(0.3)
                self.wfile.write(b"a")
                self.wfile.flush()
        elif path == "/garbage":
            self.raw(b"this is not HTTP\r\n\r\n")
        elif path == "/hangup":
            self.close_connection = True
        else:
            self.answer(200, self.path.encode("latin-1"), text)

    def handle_one_request(self):
        try:
            self.raw_requestline = self.rfile.readline(65537)
            if not self.raw_requestline or not self.parse_request():
                self.close_connection = True
                return
            self.serve()
            self.wfile.flush()
        except OSError:
            # الطرف التاني سكّر (مهلة): مش خطأ
            self.close_connection = True


class Server(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def handle_error(self, request, client_address):
        pass


def start(port=0):
    """(منفذ الخادم، منفذ ما حدا سامع عليه)"""
    server = Server(("127.0.0.1", port), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    free = socket.socket()
    free.bind(("127.0.0.1", 0))
    closed = free.getsockname()[1]
    free.close()
    return server.server_address[1], closed


if __name__ == "__main__":
    number, _ = start(int(sys.argv[1]) if len(sys.argv) > 1 else 8000)
    print("http://127.0.0.1:%d/" % number, flush=True)
    while True:
        time.sleep(3600)
