#!/usr/bin/env python3
"""Independent output oracle for the home floor. Python is verification only.
Usage: python3 scripts/test-home-floor.py dist [baseline-dist]
The built-in negative control must refuse a private or disconnected preview.
"""
from html.parser import HTMLParser
from pathlib import Path
import sys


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
    assert "/assets/home-floor.css" not in source and "/assets/home-floor-tokens.css" not in source, "no extra blocking stylesheets"
    assert doc.ids.index('factory-floor') < doc.ids.index('home-allen') < doc.ids.index('loop-title'), 'section order'
    frame, = [a for t, a in doc.tags if t == 'iframe' and a.get('id') == 'factory-floor-frame']
    assert frame['loading'] == 'lazy' and frame.get('title'), 'independent, named preview'
    assert 'srcdoc' not in frame and 'src' not in frame and 'hidden' in frame, 'preview must remain inert in the initial document'
    assert 'factory-floor-wait' in doc.ids, 'static first-paint overview required'
    inside = Document(frame['data-floor-srcdoc'])
    assert any(t == 'html' and a.get('data-mode') == 'public' for t, a in inside.tags), 'public mode required'
    assert any(t == 'base' and a.get('href') == '/now/' for t, a in inside.tags), 'same public stream base required'
    assert [a.get('src') for t, a in inside.tags if t == 'script'] == ['/now/bay-status.js', '/now/factory.js', '/now/usage-corner.js', '/now/rescue.js', '/now/workers.js', '/now/operator.js'], 'one existing floor engine and its explicit public presentation modules'
    assert frame['data-floor-srcdoc'].index('<base ') < frame['data-floor-srcdoc'].index('<link '), 'base before resource discovery'
    assert all(a.get('src', a.get('href', '/now/')).startswith('/now/') for t, a in inside.tags if t in ('link', 'script', 'img')), 'absolute public asset paths'
    assert not set(inside.ids) & {'talkOpen', 'comms', 'dTalk', 'logins'}, 'private UI forbidden'
    assert 'home-floor-frame,.home-floor-note{display:none}' in source, 'no-JS preview hidden'
    assert 'The moving floor needs JavaScript.' in source, 'explicit static fallback'
    assert any(t == 'a' and a.get('href') == '/now/' for t, a in doc.tags), 'factory entry link'
    assert sum(t == 'h1' for t, _ in doc.tags) == 1, 'one parent heading'
    assert all(not a.get('src', '').startswith(('http:', 'https:', '//')) for t, a in doc.tags if t == 'script'), 'no outside scripts'
    return doc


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
classic = Document((out / 'classic/index.html').read_text())
assert [a.get('src') for t, a in classic.tags if t == 'script' and a.get('src', '').startswith('/js/site.js')] == ['/js/site.js'], 'classic keeps its existing client URL'
if len(sys.argv) > 2:
    baseline = Path(sys.argv[2])
    old = Document((baseline / 'index.html').read_text())
    # Every old visible text item remains. The notice and original title move,
    # while classic content and anchors stay unchanged across build timestamps.
    for item in old.text:
        assert item in doc.text, f'existing text removed: {item[:70]}'
    classic = Document((out / 'classic/index.html').read_text())
    old_classic = Document((baseline / 'classic/index.html').read_text())
    assert classic.text == old_classic.text and classic.ids == old_classic.ids, 'classic content or anchors changed'
print('HOME-FLOOR PASS: public engine and stream, section order, fallback, one heading, negative controls')
