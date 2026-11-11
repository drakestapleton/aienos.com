#!/usr/bin/env python3
"""The homepage floor shell is the exact public /now/ document of the installed
floor, with three preview changes. Python is tooling and verification only; the
site build reads the generated `text ffdoc` line in om/site/floor.om.

  python3 scripts/floor-shell.py emit NOW         print the ffdoc line for NOW
  python3 scripts/floor-shell.py check DIST NOW   DIST/index.html embeds exactly that shell

NOW is a file or an http(s) URL of the public /now/ page of the floor release
that ships with the site (https://www.aienos.com/now/ once installed). Floor
markup and /now/*.js change together, so a stale shell breaks the live preview
(2026-11-09: renderStats wrote to #sPower after the floor removed it). Run
`check` against the live /now/ before every site release and after every floor
install; regenerate with `emit` when it fails.

Preview changes: <base href="/now/"> after the charset, relative asset paths
made /now/ absolute, the preview style after the stylesheets, and em dashes
written as hyphens (site copy rule). The preview style (r6, 2026-11-10) also
gives phones (600 px and below) one head row: the Live/Still/More controls sit
on the line's eyebrow row with the live text kept for screen readers, the zoom
group sits on the frame's top right, the line draws at its design size (100%)
with native horizontal pan, and the station list is one aligned column; every
width gets 150 ms colour/opacity states, a pressed state and a 2px focus ring.
Interaction states (AienosStates, 2026-11-11, measured with real pointer input):
the selected Live/Still segment dims on hover, the Rescue and operator summaries
take the station hover fill, and stations, queue summaries, those summaries and
the selected segment answer a press with opacity.
"""
import hashlib
import html
import re
import sys
import urllib.request
from pathlib import Path

PREVIEW_STYLE = """<style>
.fx-brand,.fx-strip,.fx-rail,#toasts{display:none!important}
.fx-header{height:auto;min-height:48px;padding:8px 16px;justify-content:flex-end}
.fx-controls{flex-wrap:wrap;justify-content:flex-end;gap:8px}
.fx-main{height:calc(100% - 56px);grid-template-columns:minmax(0,1fr);padding:8px;gap:0}
.fx-floorcol{min-width:0}.fx-floorcard{min-height:0}
.fx-floorhead{padding:12px 16px}.fx-stagewrap{min-height:200px}
@media(max-width:600px){.fx-clock,.fx-floormeta{display:none}.fx-header{justify-content:center}.fx-controls{justify-content:center}.fx-floorhead{padding:8px}.fx-floorhead h1{font-size:16px;line-height:24px}.fx-stagewrap{min-height:200px}.fx-main{height:calc(100% - 88px)}}
@media(max-width:600px){.fx-header{position:absolute;top:16px;right:16px;height:auto;min-height:0;padding:0;border:0;background:transparent;-webkit-backdrop-filter:none;backdrop-filter:none}.fx-controls{position:relative;flex-wrap:nowrap;gap:8px}#liveText{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}.fx-controls__more{position:absolute;top:calc(100% + 8px);right:0;z-index:40;flex-direction:column;align-items:stretch;width:min(260px,calc(100vw - 32px));padding:var(--space-3);border:1px solid var(--border);border-radius:var(--radius-2xl);background:var(--bg-primary)}.fx-main{height:auto}.fx-floorcard{overflow-x:auto;overscroll-behavior-x:contain}.fx-floorhead{position:sticky;left:0;z-index:5}.fx-floorhead .si-eyebrow{flex:0 0 100%;display:flex;align-items:center;min-height:44px}.fx-stagewrap{flex:none;width:1120px;height:600px;max-height:none;aspect-ratio:auto}#verdict{display:flex;align-items:center;min-height:44px;max-width:calc(100% - 196px)}.fx-view{position:absolute;right:8px;bottom:8px;z-index:6;gap:0;border:1px solid var(--border);border-radius:var(--radius-lg);background:var(--bg-primary)}.fx-view .si-btn{border-color:transparent}#mobileStations{grid-template-columns:minmax(0,1fr)}#mobileStations button{display:block;min-height:44px;padding:12px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}}
.si-btn,.si-seg__opt,#mobileStations button,.fx-select,summary{transition:color 150ms,background-color 150ms,border-color 150ms,opacity 150ms}
.si-btn:active{background:var(--accent-fill-hover)}.si-btn--outline:active,#mobileStations button:active{border-color:var(--accent);background:var(--bg-secondary);color:var(--accent)}.si-seg__opt:not([aria-pressed=true]):active{background:var(--bg-secondary);color:var(--text-primary)}
.si-seg__opt[aria-pressed=true]:hover{opacity:.85}.rescue-unit>summary:hover,.operator-station>details>summary:hover{background:var(--bg-secondary)}
.st:active,.bay-status__queue>summary:active,.rescue-unit>summary:active,.operator-station>details>summary:active,.si-seg__opt[aria-pressed=true]:active{opacity:.72}
.si-btn:focus-visible,.si-seg__opt:focus-visible,.fx-select:focus-visible,#mobileStations button:focus-visible,.fx-floorhead button:focus-visible,summary:focus-visible{outline:2px solid var(--focus-ring);outline-offset:2px}
@media(prefers-reduced-motion:reduce){.si-btn,.si-seg__opt,#mobileStations button,.fx-select,summary{transition:none}}
</style>
"""


def fetch(now):
    if now.startswith(('http://', 'https://')):
        with urllib.request.urlopen(now, timeout=30) as r:
            return r.read().decode('utf-8')
    return Path(now).read_text()


def shell(source):
    assert 'data-mode="public"' in source and '<base ' not in source, 'public /now/ document required'
    assert not re.search(r'id="(talkOpen|comms|dTalk|logins)"', source), 'private UI in the public document'
    assert '\t' not in source and '\r' not in source and '\\' not in source, 'unexpected characters for an Omega text literal'
    out = source.replace('<meta charset="utf-8">\n', '<meta charset="utf-8">\n<base href="/now/">\n', 1)
    out = re.sub(r'(<(?:link|script|img)\b[^>]*?\b(?:href|src)=")(?![a-z]+:|/|#)', r'\1/now/', out)
    links = list(re.finditer(r'<link rel="stylesheet"[^>]*>\n', out))
    assert links and '<base href="/now/">' in out, 'stylesheets and charset expected'
    end = links[-1].end()
    out = out[:end] + PREVIEW_STYLE + out[end:]
    return out.replace('\u2014', '-').replace('\u2013', '-')


def omega_line(doc):
    return 'text ffdoc "' + doc.replace('"', '\\"').replace('\n', '\\n') + '"'


if __name__ == '__main__':
    mode = sys.argv[1] if len(sys.argv) > 1 else ''
    if mode == 'emit' and len(sys.argv) == 3:
        doc = shell(fetch(sys.argv[2]))
        print(f'note Embedded public-only ffdoc literal: {len(doc.encode())} bytes, sha256 {hashlib.sha256(doc.encode()).hexdigest()}. Generated by scripts/floor-shell.py from the public /now/ document.')
        print(omega_line(doc))
    elif mode == 'check' and len(sys.argv) == 4:
        doc = shell(fetch(sys.argv[3]))
        index = (Path(sys.argv[2]) / 'index.html').read_text()
        found = re.search(r'data-floor-srcdoc="([^"]*)"', index)
        assert found, 'no embedded floor shell'
        embedded = html.unescape(found.group(1))
        if embedded != doc:
            want = set(re.findall(r'id="([^"]+)"', doc))
            have = set(re.findall(r'id="([^"]+)"', embedded))
            sys.exit(f'FLOOR-SHELL STALE: embedded shell differs from {sys.argv[3]}; ids missing {sorted(want - have)}, extra {sorted(have - want)}')
        print(f'FLOOR-SHELL PASS: embedded shell equals the public /now/ document of {sys.argv[3]} ({len(doc.encode())} bytes, sha256 {hashlib.sha256(doc.encode()).hexdigest()[:16]})')
    else:
        sys.exit(__doc__)
