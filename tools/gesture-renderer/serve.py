"""Serve the gesture renderer page and save the PNGs it posts.

Run from the project root:
    uv run --no-project python tools/gesture-renderer/serve.py
Then open http://127.0.0.1:8765/ ; the page renders every gesture and
POSTs each PNG to /save/<name>, which writes docs/gestures/<name>.png.
"""

from __future__ import annotations

import re
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT_DIR = HERE.parents[1] / "docs" / "gestures"
NAME_RE = re.compile(r"^/save/([a-z0-9-]{1,64})$")
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"


class Handler(SimpleHTTPRequestHandler):
    def do_POST(self) -> None:  # noqa: N802 (http.server naming)
        match = NAME_RE.match(self.path)
        length = int(self.headers.get("Content-Length", "0"))
        if not match or not 0 < length <= 5_000_000:
            self.send_error(400, "bad request")
            return
        body = self.rfile.read(length)
        if not body.startswith(PNG_MAGIC):
            self.send_error(400, "not a PNG")
            return
        OUT_DIR.mkdir(parents=True, exist_ok=True)
        (OUT_DIR / f"{match.group(1)}.png").write_bytes(body)
        self.send_response(204)
        self.end_headers()


def main() -> None:
    handler = partial(Handler, directory=str(HERE))
    server = ThreadingHTTPServer(("127.0.0.1", 8765), handler)
    print(f"Serving {HERE} on http://127.0.0.1:8765/ -> saving to {OUT_DIR}")
    server.serve_forever()


if __name__ == "__main__":
    main()
