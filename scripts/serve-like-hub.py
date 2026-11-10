#!/usr/bin/env python3
"""Serve a built dist/ the way the hub's nginx serves the release, for the local gates.

nginx on the hub gzips text/html only (its default gzip_types; measured 2026-11-10 from the MacBook:
/classic/ is sent as 24,988 gzip bytes, /assets/style.css as 50,267 plain bytes). python3 -m
http.server sends every file plain, so the throttled perf pass of scripts/test-site-browser.mjs
measured HTML at about 3.7 times its real transfer size. This server sends text/html gzip-compressed
when the client accepts gzip and every other type plain, like the hub. Everything else (directory
index.html, 404s, MIME types) is http.server's own behaviour.

  python3 scripts/serve-like-hub.py --dir dist --port 8080 [--bind 127.0.0.1]
"""
import argparse, functools, gzip, http.server, io, os


class Handler(http.server.SimpleHTTPRequestHandler):
    def send_head(self):
        path = self.translate_path(self.path)
        if os.path.isdir(path) and self.path.split("?", 1)[0].endswith("/"):
            path = os.path.join(path, "index.html")
        accepts = "gzip" in (self.headers.get("Accept-Encoding") or "")
        if not (accepts and os.path.isfile(path) and self.guess_type(path).startswith("text/html")):
            return super().send_head()
        with open(path, "rb") as fh:
            # Hub nginx leaves gzip_comp_level commented, so it uses the default, 1.
            # Measured 2026-11-10: live /classic/ gzip size equals Python gzip level 1, not level 6.
            body = gzip.compress(fh.read(), compresslevel=1)
        self.send_response(200)
        self.send_header("Content-type", "text/html; charset=utf-8")
        self.send_header("Content-Encoding", "gzip")
        self.send_header("Vary", "Accept-Encoding")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        return io.BytesIO(body)

    def log_message(self, *a):
        pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dir", required=True)
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--bind", default="127.0.0.1")
    a = ap.parse_args()
    http.server.ThreadingHTTPServer((a.bind, a.port), functools.partial(Handler, directory=a.dir)).serve_forever()


if __name__ == "__main__":
    main()
