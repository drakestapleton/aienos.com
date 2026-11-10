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
    assert not (host=='interplane.io' and re.search(r'/issues/[0-9]+(?:[?#].*)?$',value)),f'Unmapped GitHub issue number: {value}'
def check(source):Links().feed(source)
root=Path(sys.argv[1]);pages=list(root.rglob('*.html'))
assert len(pages)>=100,'missing or incomplete site output'
for page in pages:check(page.read_text())
try:check('<a href="https://github.com/aien-dev/omega">source</a>')
except AssertionError:pass
else:raise AssertionError('negative control accepted forbidden navigation')
print(f'PROJECT-LINKS PASS: {len(pages)} HTML pages, zero GitHub hrefs, planted-link negative control refused')

spark=(root/"spark/index.html").read_text()
kept = ["NVIDIA/open-gpu-kernel-modules", "src/common/sdk/nvidia/inc/nvos.h", "lines 1114 to 1118",
        "src/common/sdk/nvidia/inc/class/clc96f.h", "line 72", "580.173.02"]
for needle in kept:
 assert needle in spark, "external citation provenance retained as text: " + needle
assert "https://github.com/NVIDIA" not in spark, "link policy: NVIDIA citation stays text, not a GitHub URL"
try:check('<a href="https://interplane.io/drakestapleton/omega-mv/issues/515">source</a>')
except AssertionError:pass
else:raise AssertionError("negative control accepted unmapped issue number")
