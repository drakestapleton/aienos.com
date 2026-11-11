#!/usr/bin/env python3
"""Independent output oracle for the home floor. Python is verification only.
Usage: python3 scripts/test-home-floor.py dist [baseline-dist]
The built-in negative controls must refuse a private or disconnected preview
and the old boxed layout, whose live floor covered about 60% of the screen.
The geometry check serves dist on 127.0.0.1 and asks headless Chrome
(CHROME, default google-chrome, as scripts/test-site-browser.mjs) for the
live floor's computed box at each screen size.
"""
from functools import partial
from html.parser import HTMLParser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading


class Document(HTMLParser):
    def __init__(self, source):
        super().__init__(convert_charrefs=True)
        self.tags = []
        self.ids = []
        self.text = []
        self.skip = 0
        self.feed(source)

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.tags.append((tag, attrs))
        if 'id' in attrs:
            self.ids.append(attrs['id'])
        if tag in ('script', 'style'):
            self.skip += 1

    def handle_endtag(self, tag):
        if tag in ('script', 'style'):
            self.skip -= 1

    def handle_data(self, data):
        if not self.skip and data.strip():
            self.text.append(' '.join(data.split()))


def check(source):
    doc = Document(source)
    clients = [a.get('src') for t, a in doc.tags if t == 'script' and a.get('src', '').startswith('/js/site.js')]
    assert len(clients) == 1 and clients[0].startswith('/js/site.js?v=') and not clients[0].endswith('='), 'root must bypass the cached pre-floor client'
    assert "<style data-home-floor>" in source, "styles available before first paint"
    sheets = [a.get('href', '') for t, a in doc.tags if t == 'link' and 'stylesheet' in a.get('rel', '').split()]
    assert not [h for h in sheets if 'floor' in h], f"no extra blocking stylesheets for the floor: {[h for h in sheets if 'floor' in h]}"
    assert sheets == HOME_SHEETS, f"render-blocking stylesheets on / must be exactly {HOME_SHEETS}, got {sheets}"
    assert source.index('<style>') < source.index('<style data-home-floor>'), 'shared styles inline, ahead of the floor style'
    assert doc.ids.index('factory-floor') < doc.ids.index('home-allen') < doc.ids.index('go-deeper') < doc.ids.index('follow'), 'section order'
    assert 'loop-title' not in doc.ids and 'machines' not in doc.ids, 'the record lives on /record/, not the homepage'
    frame, = [a for t, a in doc.tags if t == 'iframe' and a.get('id') == 'factory-floor-frame']
    assert frame['loading'] == 'lazy' and frame.get('title'), 'independent, named preview'
    assert 'srcdoc' not in frame and 'src' not in frame and 'hidden' in frame, 'preview must remain inert in the initial document'
    assert 'factory-floor-wait' in doc.ids, 'static first-paint overview required'
    inside = Document(frame['data-floor-srcdoc'])
    assert any(t == 'html' and a.get('data-mode') == 'public' for t, a in inside.tags), 'public mode required'
    assert any(t == 'base' and a.get('href') == '/now/' for t, a in inside.tags), 'same public stream base required'
    assert [a.get('src') for t, a in inside.tags if t == 'script'] == ['/now/bay-status.js', '/now/factory.js', '/now/senses.js', '/now/usage-corner.js', '/now/rescue.js', '/now/workers.js', '/now/operator.js'], 'one existing floor engine and its explicit public presentation modules'
    assert frame['data-floor-srcdoc'].index('<base ') < frame['data-floor-srcdoc'].index('<link '), 'base before resource discovery'
    assert all(a.get('src', a.get('href', '/now/')).startswith('/now/') for t, a in inside.tags if t in ('link', 'script', 'img')), 'absolute public asset paths'
    assert not set(inside.ids) & {'talkOpen', 'comms', 'dTalk', 'logins'}, 'private UI forbidden'
    assert 'home-floor-frame,.home-floor-note{display:none}' in source, 'no-JS preview hidden'
    assert 'The moving floor needs JavaScript.' in source, 'explicit static fallback'
    assert any(t == 'a' and a.get('href') == '/now/' for t, a in doc.tags), 'factory entry link'
    assert sum(t == 'h1' for t, _ in doc.tags) == 1, 'one parent heading'
    assert all(not a.get('src', '').startswith(('http:', 'https:', '//')) for t, a in doc.tags if t == 'script'), 'no outside scripts'
    assert 'github' not in source.lower(), 'the homepage names no GitHub host'
    follow = source[source.index('id="follow"'):]
    follow = Document(follow[:follow.index('</section>')])
    assert [a.get('href') for t, a in follow.tags if t == 'a'][:9] == FOLLOW, 'follow block holds the nine cards in order'
    assert not any('source-link' in a.get('class', '') for t, a in doc.tags), 'no separate source box'
    return doc


FOLLOW = ['/alpha/', '/learn/', '/hive/', '/now/', '/progress/', 'https://x.com/drakestapleton', 'mailto:drake@aienos.com', '/contact/', 'https://interplane.io/explore']
# Drake 2026-11-09, pass two: the old Follow prose and link labels retired from
# the homepage; the cards above link the same places and /classic/ keeps them.
PASS2_RETIRED = ['Follow me on X', 'Follow the work.',
                 'Watch the repositories, read the receipts, open an issue. Release artifacts and installation instructions are on',
                 'the Alpha page', '; source, qualification and deployment are separate states.',
                 'Learning to code with AI? You are welcome here.', 'Start with a practical working method', ', then',
                 'watch my agents and me in Hive', ': the instructions, the models, the corrections, and the work as it happens.',
                 'GitHub: aien-dev', 'Aien core tree', 'Now: what is being done today', 'Project progress', 'Want to reach me?',
                 'Follow me on X, @drakestapleton', ', email', ', or read', 'where I am and how to reach me']


# Render-blocking stylesheets on / (bay 7 F2, 2026-11-10; AienosPerf 2026-11-11): one palette file, the site
# palette plus the floor's tokens (raw colours live only in token files); the shared sheets ride inline in one
# <style> before the floor's own. Adding a stylesheet to / must change this list.
HOME_SHEETS = ['/assets/home-tokens.css']

# Drake 2026-11-09: the factory is the main attraction, at least 80% of the screen.
SIZES = [(1440, 900), (1280, 800), (1024, 768), (390, 844)]
MIN_SHARE = 0.80
PROBE = '/__home-floor-probe__.html'
DONE = '/__home-floor-probe-done__'
# Each size is a same-origin iframe, so the homepage sees exactly that viewport
# and its own media queries. The probe waits for the deferred client to show
# the live floor, then records the part of its border box inside the first
# screen, the whole viewport (scrollbar included) being the denominator.
PROBE_SCRIPT = """
const seen = {};
function look(f) {
  const d = f.contentDocument, w = f.contentWindow;
  const e = d && d.getElementById('factory-floor-frame');
  if (!e || e.hidden || w.scrollY !== 0) return false;
  const r = e.getBoundingClientRect(), vw = w.innerWidth, vh = w.innerHeight;
  const x = Math.max(0, Math.min(r.right, vw) - Math.max(r.left, 0));
  const y = Math.max(0, Math.min(r.bottom, vh) - Math.max(r.top, 0));
  const head = d.querySelector('.aien-header, body > header');
  const small = [...d.querySelectorAll('.home-floor a, .home-floor button, .home-strip a, .home-deeper a, .home-allen a')]
    .filter(a => a.offsetParent && a.getBoundingClientRect().height < 44).map(a => a.textContent.trim().slice(0, 40));
  const h1 = d.querySelector('.home-floor h1'), enter = d.querySelector('.home-floor-enter');
  const hr = h1.getBoundingClientRect(), er = enter.getBoundingClientRect();
  const follow = d.getElementById('follow');
  const tiny = [...d.querySelectorAll('.home-deeper span, .home-allen p, .home-floor-note')]
    .filter(p => p.offsetParent && parseFloat(w.getComputedStyle(p).fontSize) < 16).map(p => p.textContent.trim().slice(0, 40));
  seen[f.dataset.size] = { vw, vh, left: r.left, top: r.top, width: r.width, height: r.height,
    share: x * y / (vw * vh), nav: head ? head.getBoundingClientRect().height : null,
    live: e.hasAttribute('srcdoc') && !e.hasAttribute('src'),
    doc: d.documentElement.scrollHeight, overflow: d.documentElement.scrollWidth - d.documentElement.clientWidth,
    small, tiny, h1lines: Math.round(hr.height / parseFloat(w.getComputedStyle(h1).lineHeight)),
    beside: er.left >= hr.right && er.top < hr.bottom && er.bottom > hr.top, follow: follow.getBoundingClientRect().height };
  return true;
}
const frames = [...document.querySelectorAll('iframe')];
(function tick() {
  if (frames.filter(f => !(f.dataset.size in seen) && !look(f)).length) setTimeout(tick, 50);
  else fetch(DONE, { method: 'POST', body: JSON.stringify(seen) });
})();
"""
# The released 152e3b0 geometry: a boxed floor inside the page container,
# a 64px two-line head and a frame of clamp(380px, 62vw, 680px), 1080px on phones.
OLD_LAYOUT = ('<style data-old-floor>.home-floor{margin-inline:0!important;padding:var(--space-6) 0 var(--space-4)!important}'
              '.home-floor-stage{display:block!important;height:auto!important}'
              '.home-floor-head{margin:0 0 var(--space-4)!important;padding:0!important;max-width:none!important;flex-wrap:wrap}.home-floor-head>div{display:block!important}'
              '.home-floor h1{font-size:36px!important;line-height:40px!important}.home-floor-kicker{margin:0 0 var(--space-2)!important}'
              '.home-floor-enter{min-height:44px!important}'
              '.home-floor-frame{height:clamp(380px,62vw,680px)!important;border:1px solid var(--border)!important;border-radius:var(--radius-2xl)!important}'
              '@media(max-width:600px){.home-floor-frame{height:1080px!important}.home-floor-enter{width:100%}.home-floor-head>div{display:block!important}'
              '.home-floor h1{font-size:28px!important;line-height:32px!important}.home-floor-kicker{font-size:12px!important}}</style>')


def measure(out, mutate=None):
    """Return {"WxH": box} for SIZES, as computed by headless Chrome.
    Chrome runs in real time, not virtual time: under a virtual-time budget
    the client's requestAnimationFrame callbacks sometimes never ran, so the
    probe timed out with frames still waiting (2026-11-09, 3 of 5 runs). The
    probe posts its measurement back and Chrome is stopped once it arrives."""
    probe = ('<!doctype html><meta charset="utf-8"><body style="margin:0">'
             + ''.join(f'<iframe data-size="{w}x{h}" src="/" style="display:block;border:0;width:{w}px;height:{h}px"></iframe>' for w, h in SIZES)
             + f'<script>const DONE = {json.dumps(DONE)};' + PROBE_SCRIPT + '</script>').encode()
    posted, arrived = [], threading.Event()

    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def send_body(self, body):
            self.send_response(200)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            path = self.path.split('?')[0]
            if path == PROBE:
                return self.send_body(probe)
            if path in ('/', '/index.html') and mutate:
                return self.send_body(mutate((out / 'index.html').read_text()).encode())
            return super().do_GET()

        def do_POST(self):
            if self.path != DONE:
                return self.send_error(404)
            posted.append(self.rfile.read(int(self.headers['Content-Length'])).decode())
            self.send_body(b'')
            arrived.set()

    server = ThreadingHTTPServer(('127.0.0.1', 0), partial(Handler, directory=str(out)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
            chrome = subprocess.Popen([os.environ.get('CHROME', 'google-chrome'), '--headless=new', '--disable-gpu',
                                       '--disable-software-rasterizer', '--no-first-run', '--no-default-browser-check',
                                       '--disable-extensions', '--disable-background-networking', '--disable-component-update',
                                       '--disable-sync', '--metrics-recording-only', f'--user-data-dir={profile}',
                                       '--window-size=1600,1000', '--remote-debugging-port=0',
                                       f'http://127.0.0.1:{server.server_address[1]}{PROBE}'],
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            try:
                arrived.wait(120)
            finally:
                os.killpg(chrome.pid, signal.SIGTERM)
                chrome.wait(30)
    finally:
        server.shutdown()
    assert posted, 'probe produced no measurement within 120 s'
    boxes = json.loads(posted[0])
    assert sorted(boxes) == sorted(f'{w}x{h}' for w, h in SIZES), 'every size measured'
    return boxes


def check_share(boxes):
    for size, box in boxes.items():
        assert box['live'], f'{size}: live floor not activated with its public shell'
        assert box['share'] >= MIN_SHARE, f'{size}: live floor covers {box["share"]:.1%} of the screen, under {MIN_SHARE:.0%}'


out = Path(sys.argv[1])
source = (out / 'index.html').read_text()
doc = check(source)
for old, new in [('data-mode=&quot;public&quot;', 'data-mode=&quot;private&quot;'), ('href=&quot;/now/&quot;', 'href=&quot;/wrong/&quot;'), ('src="/js/site.js?v=floor-paint-1"', 'src="/js/site.js"')]:
    assert old in source, 'negative control target exists'
    try:
        check(source.replace(old, new, 1))
    except AssertionError:
        pass
    else:
        raise AssertionError('negative control accepted')
boxes = measure(out)
for size, box in boxes.items():
    print(f'floor {size}: {box["share"]:.1%} of the screen, frame {box["width"]:.0f}x{box["height"]:.0f} at y={box["top"]:.0f}, nav {box["nav"]}, document {box["doc"]}px')
check_share(boxes)
phone = boxes['390x844']
assert phone['doc'] < 4000, f'phone homepage is {phone["doc"]}px tall, over 4000'
for size, box in boxes.items():
    assert box['overflow'] <= 0, f'{size}: horizontal scroll of {box["overflow"]}px'
    assert not box['small'], f'{size}: tap targets under 44px: {box["small"]}'
assert not phone['tiny'], f'390x844: body text under 16px on phone: {phone["tiny"]}'
assert phone['h1lines'] == 1 and phone['beside'], f'390x844: heading must be one line beside the factory button, got {phone["h1lines"]} lines'
for size, box in boxes.items():
    if size != '390x844':
        assert box['follow'] <= 420, f'{size}: follow block is {box["follow"]:.0f}px tall, over 420'
record = Document((out / 'record/index.html').read_text())
for i in ('machines', 'speed', 'loop-title'):
    assert i in record.ids, f'/record/ is missing #{i}'
assert source.count('</head>') == 1, 'old-layout negative control target exists'
old_boxes = measure(out, lambda s: s.replace('</head>', OLD_LAYOUT + '</head>'))
print('old layout control: ' + ', '.join(f'{size} {box["share"]:.1%}' for size, box in old_boxes.items()))
try:
    check_share(old_boxes)
except AssertionError:
    pass
else:
    raise AssertionError('negative control accepted the old boxed layout')
classic = Document((out / 'classic/index.html').read_text())
assert [a.get('src') for t, a in classic.tags if t == 'script' and a.get('src', '').startswith('/js/site.js')] == ['/js/site.js'], 'classic keeps its existing client URL'
if len(sys.argv) > 2:
    baseline = Path(sys.argv[2])
    old = Document((baseline / 'index.html').read_text())
    # Pass two moved these Follow cluster lines into the nine cards, which name
    # the same destinations; any other retired text still fails.
    retired = set(PASS2_RETIRED)
    assert retired <= set(old.text), 'retired text list names only real baseline text'
    # Every old visible text item remains, on the homepage or moved to /record/.
    # Classic content and anchors stay unchanged across build timestamps.
    for item in old.text:
        assert item in retired or item in doc.text or item in record.text, f'existing text removed: {item[:70]}'
    for i in old.ids:
        assert i in doc.ids or i in record.ids, f'existing anchor removed: #{i}'
    classic = Document((out / 'classic/index.html').read_text())
    old_classic = Document((baseline / 'classic/index.html').read_text())
    assert classic.text == old_classic.text and classic.ids == old_classic.ids, 'classic content or anchors changed'
print(f'HOME-FLOOR PASS: public engine and stream, section order, fallback, one heading, floor at least {MIN_SHARE:.0%} of the screen at '
      + ', '.join(f'{w}x{h}' for w, h in SIZES) + ', phone under 4000px, one-line phone heading, follow at most 420px on desktop, nine follow cards, no GitHub, no sideways scroll, 44px targets, 16px text, record holds the moved content, negative controls')
