"""Check initial static module and stylesheet costs of a normal Vite build."""
import gzip
from html.parser import HTMLParser
from pathlib import Path
import sys

root = Path(sys.argv[1] if len(sys.argv) > 1 else "web/dist")
assets = set()


class Entry(HTMLParser):
    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "script" and "src" in a:
            assets.add(a["src"])
        elif tag == "link" and a.get("rel") in ("stylesheet", "modulepreload"):
            assets.add(a["href"])


Entry().feed((root / "index.html").read_text())
if not all(any(file.endswith(suffix) for file in assets) for suffix in [".js", ".css"]):
    sys.exit("Missing entry code or styles")
size = sum(len(gzip.compress((root / "assets" / Path(file).name).read_bytes(), 6))
           for file in assets)
print(f"Field entry including preloads: {size:,} bytes gzip")
if size > 50 * 1024:
    sys.exit("Field entry exceeds 50 KiB gzip. Inspect eagerly loaded dependencies.")
