#!/usr/bin/env python3
"""Public navigation oracle. Examples and archived source provenance stay text."""
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urlsplit
import sys,re
class Links(HTMLParser):
 def handle_starttag(self,tag,attrs):
  for key,value in attrs:
   if key=='href' and value:
    host=(urlsplit(value).hostname or '').lower()
    assert host not in ('github.com','www.github.com'),f'GitHub navigation remains: {value}'
    assert not (host=='github.com/drakestapleton' and re.search(r'/issues/[0-9]+(?:[?#].*)?$',value)),f'Unmapped GitHub issue number: {value}'
    assert not re.search(r'&(#[0-9]+|#x[0-9a-fA-F]+|[A-Za-z]+);',value),f'href escaped twice (an entity survives decoding): {value}'
def check(source):Links().feed(source)
root=Path(sys.argv[1]);pages=list(root.rglob('*.html'))
# The English site writes 92 HTML files (main a0bb31a7); the old floor of 100 counted the retired /zh-CN/ copies.
assert len(pages)>=92,'missing or incomplete site output'
for page in pages:check(page.read_text())
try:check('<a href="https://github.com/aien-dev/omega">source</a>')
except AssertionError:pass
else:raise AssertionError('negative control accepted forbidden navigation')
try:check('<a href="https://github.com/drakestapleton/omega-mv/blob/main/docs/OMEGA.md&amp;&#35;35;1-the-parts">source</a>')
except AssertionError:pass
else:raise AssertionError('negative control accepted a twice-escaped href')
print(f'PROJECT-LINKS PASS: {len(pages)} HTML pages, zero GitHub hrefs, no twice-escaped href, planted-link negative controls refused')

spark=(root/"spark/index.html").read_text()
kept = ["NVIDIA/open-gpu-kernel-modules", "src/common/sdk/nvidia/inc/nvos.h", "lines 1114 to 1118",
        "src/common/sdk/nvidia/inc/class/clc96f.h", "line 72", "580.173.02"]
for needle in kept:
 assert needle in spark, "external citation provenance retained as text: " + needle
assert "https://github.com/NVIDIA" not in spark, "link policy: NVIDIA citation stays text, not a GitHub URL"
try:check('<a href="https://github.com/drakestapleton/omega-mv/issues/515">source</a>')
except AssertionError:pass
else:raise AssertionError("negative control accepted unmapped issue number")
