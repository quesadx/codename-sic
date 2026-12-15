#!/usr/bin/env python3
"""Dev server for the web build (D-0058): serves target/web and, when
KSIC_NEXTCLOUD_URL is set, forwards /dav/... to <that url>/remote.php/dav/... so the
browser only ever talks to its own origin and Nextcloud's missing CORS headers do not matter.

Stdlib only, no state. It never logs or stores the Authorization header.
shortcut: dev only, buffers whole bodies and has no TLS; M34-006 replaces it with `ksic serve`.
"""
import http.client
import os
import sys
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "web")
UPSTREAM = os.environ.get("KSIC_NEXTCLOUD_URL", "").rstrip("/")
PORT = int(os.environ.get("KSIC_WEB_PORT", "8765"))
# Request headers WebDAV needs; everything else (cookies, host, ...) stays out.
FORWARD = ("authorization", "depth", "if-match", "if-none-match", "content-type", "destination", "overwrite")


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")  # a rebuild must show on reload
        super().end_headers()

    def log_message(self, fmt, *args):  # the request line has no credentials; keep it short
        sys.stderr.write("%s %s\n" % (self.command, self.path.split("?")[0]))

    def proxy(self):
        if not UPSTREAM:
            self.send_error(503, "set KSIC_NEXTCLOUD_URL to enable /dav/")
            return
        target = urlsplit(UPSTREAM)
        path = "/remote.php/dav/" + self.path[len("/dav/"):]
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length) if length else None
        headers = {k: v for k, v in self.headers.items() if k.lower() in FORWARD}
        cls = http.client.HTTPSConnection if target.scheme == "https" else http.client.HTTPConnection
        conn = cls(target.netloc, timeout=60)
        try:
            conn.request(self.command, (target.path.rstrip("/") + path), body, headers)
            reply = conn.getresponse()
            data = reply.read()
        except OSError as error:
            self.send_error(502, "Nextcloud unreachable: %s" % error.__class__.__name__)
            return
        finally:
            conn.close()
        self.send_response(reply.status)
        for key, value in reply.getheaders():
            if key.lower() in ("content-type", "etag", "dav", "location", "last-modified"):
                self.send_header(key, value)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def _dav(self):
        if self.path.startswith("/dav/"):
            self.proxy()
        else:
            self.send_error(405)

    do_PROPFIND = do_PUT = do_DELETE = do_MKCOL = do_MOVE = do_COPY = do_OPTIONS = _dav

    def do_GET(self):
        self.proxy() if self.path.startswith("/dav/") else super().do_GET()

    def do_HEAD(self):
        self.proxy() if self.path.startswith("/dav/") else super().do_HEAD()


if __name__ == "__main__":
    print(f"ksic web: http://localhost:{PORT}/  (/dav/ -> {UPSTREAM or 'off: set KSIC_NEXTCLOUD_URL'})", file=sys.stderr)
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
