// No dependencies: node scripts/test-allen-intro.cjs [dist/js/allen-intro.js]
const { readFileSync } = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const { test } = require('node:test');
const { randomUUID } = require('node:crypto');
const source = readFileSync(process.argv[2] || 'public/js/allen-intro.js', 'utf8');
const key = 'aien-allen-intro-consent';
const seenKey = 'aien-allen-intro-seen';
const X_ORIGINS = ['https://static.ads-twitter.com', 'https://analytics.twitter.com', 'https://t.co'];
const PIXEL_NOTE = ': my X pixel, loaded because you said hello';

function page({ stored, privacy = false, blocked = false, blockedLocal = blocked, session, local, hash = '', search = '', failNo = false, configured = false, gpc = false, chat, resources = [] } = {}) {
  // Fixture event IDs exist only in this isolated VM, never in deployed config.
  const code = configured ? source.replace("pageVisit: '', introducedToAllen: ''", "pageVisit: 'tw-rfrlz-testvisit', introducedToAllen: 'tw-rfrlz-testintro'") : source;
  const storage = local || new Map(stored === undefined ? [] : [[key, stored]]);
  const sessionData = session || new Map();
  const loads = [];
  const events = {};
  const network = [];
  const writes = [];
  // Resource timing as the browser records it: same-origin files plus any given outside ones.
  const entries = ['https://www.aienos.com/assets/style.css', 'https://www.aienos.com/js/allen-intro.js', ...resources].map(name => ({ name }));
  const observers = [];
  function record(names) {
    const fresh = names.map(name => ({ name }));
    entries.push(...fresh);
    for (const fn of observers) fn({ getEntries: () => fresh });
  }
  let reloads = 0;
  let context;
  const nodes = {};
  function node(id) {
    return nodes[id] ||= {
      dataset: {}, open: false, hidden: true, isConnected: true, textContent: '',
      addEventListener(name, fn) { this[name] = fn; },
      focus() { document.activeElement = this; },
      showModal() { this.open = true; }, close() { this.open = false; },
    };
  }
  for (const id of ['allen-intro-trackers', 'allen-intro-facts']) {
    node(id).items = [];
    node(id).appendChild = function (child) { this.items.push(child.textContent); };
  }
  if (chat) node('allen').dataset.mode = chat;
  const document = {
    referrer: '',
    activeElement: node('previous'),
    getElementById(id) {
      if ((id === 'allen-intro-privacy' && !privacy) || (id === 'allen' && !chat)) return null;
      return node(id);
    },
    querySelectorAll(selector) { return privacy ? [node(selector)] : []; },
    createElement(tag) {
      if (tag === 'script') return {};
      // The panel may only build text list items; anything else could load something.
      assert.ok(['li', 'dt', 'dd'].includes(tag), `unexpected element ${tag}`);
      return { tag, textContent: '' };
    },
    getElementsByTagName() {
      return [{ parentNode: { insertBefore(script) { loads.push(script.src); record(X_ORIGINS.map(o => o + '/uwt.js')); } } }];
    },
  };
  const localStorage = {
    getItem(k) { if (blockedLocal) throw Error('blocked'); return storage.get(k) || null; },
    setItem(k, v) { if (blockedLocal || (failNo && v === 'no')) throw Error('blocked'); writes.push(k); storage.set(k, v); },
    removeItem(k) { if (blockedLocal) throw Error('blocked'); storage.delete(k); },
  };
  const sessionStorage = {
    getItem(k) { if (blocked) throw Error('blocked'); return sessionData.get(k) || null; },
    setItem(k, v) { if (blocked) throw Error('blocked'); writes.push(k); sessionData.set(k, v); },
    removeItem(k) { if (blocked) throw Error('blocked'); sessionData.delete(k); },
  };
  const window = {
    crypto: { randomUUID },
    location: { hash, pathname: '/privacy/', search, href: 'https://www.aienos.com/privacy/', origin: 'https://www.aienos.com', reload() { reloads++; } },
    addEventListener(name, fn) { events[name] = fn; },
    navigator: { globalPrivacyControl: gpc, userAgent: 'TestAgent/1', platform: 'TestOS', languages: ['en-US'], doNotTrack: '1', cookieEnabled: true,
      sendBeacon(url) { network.push(url); return true; } },
    screen: { width: 1280, height: 800 },
    performance: { getEntriesByType(type) { assert.equal(type, 'resource'); return entries.slice(); } },
    PerformanceObserver: class { constructor(fn) { this.fn = fn; } observe(opts) { assert.equal(opts.type, 'resource'); observers.push(this.fn); } },
    fetch(url) { network.push(String(url)); },
  };
  context = vm.createContext({ document, localStorage, sessionStorage, window, URLSearchParams, URL,
    history: { replaceState() { window.location.hash = ''; } },
    fetch: window.fetch, XMLHttpRequest: class { open(m, url) { network.push(url); } send() {} },
    Image: class { set src(url) { network.push(url); } },
  });
  // Browsers expose window properties as globals; preserve that for the official snippet.
  Object.defineProperty(context, 'twq', { get() { return window.twq; } });
  vm.runInContext(code, context);
  const dialog = nodes['aien-allen-intro'];
  return { nodes, dialog, document, loads, storage, sessionData, window, localStorage, network, entries, writes,
    reloads: () => reloads, runAgain: () => vm.runInContext(code, context),
    clearElsewhere() { storage.clear(); events.storage({ key: null, newValue: null, storageArea: localStorage }); },
    queued: () => Array.from(window.twq?.queue || [], args => Array.from(args)),
    who() { nodes['allen-intro-who'].open = true; nodes['allen-intro-who'].toggle(); },
  };
}

function noPixel(p) {
  assert.deepEqual(p.loads, [], 'no external pixel load before explicit consent');
  assert.equal(p.window.twq, undefined, 'no twq before explicit consent');
}

test('unknown, invalid, refused and unavailable storage never load X', () => {
  for (const options of [{}, { stored: 'no' }, { stored: 'YES' }, { blocked: true }]) noPixel(page(options));
});
test('No persists, dismisses and remains tracking-free after navigation', () => {
  const p = page();
  assert.equal(p.dialog.open, true);
  p.nodes['allen-intro-no'].click();
  assert.equal(p.dialog.open, false);
  assert.equal(p.storage.get(key), 'no');
  noPixel(p);
  const next = page({ stored: p.storage.get(key) });
  assert.equal(next.dialog.open, false);
  noPixel(next);
});
test('Escape means No, and privacy is readable without the dialog', () => {
  const p = page();
  let prevented = false;
  p.dialog.cancel({ preventDefault() { prevented = true; } });
  assert.equal(prevented, true);
  assert.equal(p.storage.get(key), 'no');
  noPixel(p);
  const privacy = page({ privacy: true });
  assert.equal(privacy.dialog.open, false);
  assert.equal(privacy.storage.has(seenKey), false, 'not shown, so not spent');
  noPixel(privacy);
});
test('introducing yourself runs the exact official configuration once per document', () => {
  const p = page();
  p.nodes['allen-intro-yes'].click();
  p.nodes['allen-intro-yes'].click();
  p.runAgain();
  assert.deepEqual(p.loads, ['https://static.ads-twitter.com/uwt.js']);
  assert.deepEqual(p.queued(), [['config', 'rfrlz']]);
  assert.equal(p.storage.get(key), 'yes');
  assert.deepEqual(page({ stored: 'yes' }).queued(), [['config', 'rfrlz']]);
});
test('once only: the first display is recorded, and an unanswered popup is no consent', () => {
  const first = page();
  assert.equal(first.dialog.open, true);
  assert.equal(first.storage.get(seenKey), '1');
  assert.equal(first.storage.has(key), false, 'no choice was made');
  noPixel(first);
  // The visitor leaves without answering; the next page neither asks again nor tracks.
  const second = page({ local: first.storage, session: first.sessionData });
  assert.equal(second.dialog.open, false);
  noPixel(second);
});
test('negative control: clearing storage shows the popup again, and still gives no consent', () => {
  const first = page();
  assert.equal(page({ local: first.storage }).dialog.open, false, 'seen suppresses before the control');
  first.storage.clear();
  const again = page({ local: first.storage });
  assert.equal(again.dialog.open, true);
  noPixel(again);
});
test('without local storage, the popup opens at most once per tab session', () => {
  const first = page({ blockedLocal: true });
  assert.equal(first.dialog.open, true);
  assert.equal(first.sessionData.get(seenKey), '1');
  assert.equal(page({ blockedLocal: true, session: first.sessionData }).dialog.open, false);
  assert.equal(page({ blockedLocal: true }).dialog.open, true, 'a new tab session asks again');
});
test('Review my choice reopens the dialog after it was seen', () => {
  for (const local of [new Map([[seenKey, '1']]), new Map([[seenKey, '1'], [key, 'no']])]) {
    const p = page({ privacy: true, local });
    assert.equal(p.dialog.open, false);
    const review = p.nodes['[data-allen-intro-open]'];
    assert.equal(review.hidden, false);
    review.focus();
    review.click();
    assert.equal(p.dialog.open, true);
    assert.equal(p.document.activeElement, p.nodes['allen-intro-no']);
    p.dialog.cancel({ preventDefault() {} });
    assert.equal(p.dialog.open, false);
    assert.equal(p.document.activeElement, review);
    noPixel(p);
  }
});
test('Global Privacy Control: the popup never offers the pixel on its own', () => {
  const p = page({ gpc: true });
  assert.equal(p.dialog.open, false);
  assert.equal(p.storage.has(seenKey), false, 'not shown, so not spent');
  noPixel(p);
  // An explicit review still offers it; a choice already made still applies.
  const review = page({ gpc: true, privacy: true });
  review.nodes['[data-allen-intro-open]'].click();
  assert.equal(review.dialog.open, true);
  assert.deepEqual(page({ gpc: true, stored: 'yes' }).loads, ['https://static.ads-twitter.com/uwt.js']);
  // Negative control: without GPC the same first visit does open it.
  assert.equal(page({ gpc: false }).dialog.open, true);
});
test('the chat page: no popup by itself, and an anonymous chat never loads the pixel', () => {
  const anon = page({ stored: 'yes', chat: 'anonymous' });
  noPixel(anon);
  const fresh = page({ chat: 'anonymous' });
  assert.equal(fresh.dialog.open, false);
  assert.equal(fresh.storage.has(seenKey), false);
  // Saying hello beside an anonymous chat records the choice but loads nothing here.
  const ask = page({ chat: 'anonymous', privacy: true });
  ask.nodes['[data-allen-intro-open]'].click();
  ask.nodes['allen-intro-yes'].click();
  assert.equal(ask.storage.get(key), 'yes');
  noPixel(ask);
  // Negative control: a remembered chat with a stored yes does load it.
  assert.deepEqual(page({ stored: 'yes', chat: 'remembered' }).loads, ['https://static.ads-twitter.com/uwt.js']);
});
test('saying hello writes only the pixel choice and the seen mark, never a chat memory key', () => {
  const p = page({ search: '?twclid=landing-test' });
  p.nodes['allen-intro-yes'].click();
  assert.deepEqual([...new Set(p.writes)].sort(), [key, seenKey, 'aien-allen-intro-twclid'].sort());
  assert.equal(source.includes('allen.key'), false, 'the consent script never touches the chat key');
});
test('who can see me: 0 outside sites before consent, then the X origins named as the pixel', () => {
  const p = page();
  p.who();
  assert.equal(p.nodes['allen-intro-tracker-count'].textContent, '0');
  assert.equal(p.nodes['allen-intro-trackers-none'].hidden, false);
  assert.deepEqual(p.nodes['allen-intro-trackers'].items, []);
  p.nodes['allen-intro-yes'].click();
  assert.equal(p.nodes['allen-intro-tracker-count'].textContent, String(X_ORIGINS.length));
  assert.equal(p.nodes['allen-intro-trackers-none'].hidden, true);
  assert.deepEqual(p.nodes['allen-intro-trackers'].items, X_ORIGINS.map(o => new URL(o).host + PIXEL_NOTE));
});
test('who can see me lists other outside origins plainly, never as the pixel', () => {
  const p = page({ resources: ['https://www.youtube-nocookie.com/embed/x', 'https://www.youtube-nocookie.com/other'] });
  p.who();
  assert.deepEqual(p.nodes['allen-intro-trackers'].items, ['www.youtube-nocookie.com']);
  assert.equal(p.nodes['allen-intro-tracker-count'].textContent, '1');
  noPixel(p);
  // An X host present without a yes in this document is not called my pixel.
  const link = page({ resources: ['https://t.co/link'] });
  link.who();
  assert.deepEqual(link.nodes['allen-intro-trackers'].items, ['t.co']);
  noPixel(link);
});
test('the panel makes no network request, stores nothing and reads only local facts', () => {
  const p = page({ local: new Map([[seenKey, '1']]) });
  const before = p.entries.length;
  p.who();
  p.who();
  assert.equal(p.entries.length, before, 'no new resource entries');
  assert.deepEqual(p.network, [], 'no fetch, beacon, XHR or image');
  assert.deepEqual(p.writes, [], 'no storage writes');
  const facts = p.nodes['allen-intro-facts'].items;
  assert.equal(facts.length, 18, 'nine facts, each once');
  const pairs = Object.fromEntries(Array.from({ length: 9 }, (_, i) => [facts[2 * i], facts[2 * i + 1]]));
  assert.equal(pairs.Browser, 'TestAgent/1');
  assert.equal(pairs['Screen size'], '1280 x 800');
  assert.equal(pairs['Do Not Track'], 'on');
  assert.equal(pairs['Global Privacy Control'], 'off');
  assert.equal(pairs['Came from'], 'no referrer sent');
  noPixel(p);
});
test('revocation stops on reload, including failed persistent writes', () => {
  for (const failNo of [false, true]) {
    const p = page({ stored: 'yes', privacy: true, failNo });
    p.nodes['[data-allen-intro-stop]'].click();
    assert.equal(p.reloads(), 1);
    noPixel(page({ stored: p.storage.get(key), session: p.sessionData, hash: p.window.location.hash }));
  }
});
test('cross-tab localStorage.clear revokes an active pixel', () => {
  const p = page({ stored: 'yes' });
  p.clearElsewhere();
  assert.equal(p.reloads(), 1);
  noPixel(page());
});
test('twclid is retained only after consent and removed on refusal', () => {
  for (const stored of [undefined, 'no']) {
    const p = page({ stored, search: '?twclid=landing-test' });
    assert.equal(p.storage.has('aien-allen-intro-twclid'), false);
    noPixel(p);
  }
  const p = page({ search: '?twclid=landing-test' });
  p.nodes['allen-intro-yes'].click();
  assert.equal(p.storage.get('aien-allen-intro-twclid'), 'landing-test');
  p.nodes['allen-intro-no'].click();
  assert.equal(p.storage.has('aien-allen-intro-twclid'), false);
  assert.equal(page({ stored: 'yes', search: '?twclid=return-test' }).storage.get('aien-allen-intro-twclid'), 'return-test');
});
test('configured events require consent and carry distinct deduplication IDs', () => {
  const p = page({ configured: true });
  noPixel(p);
  p.nodes['allen-intro-yes'].click();
  p.nodes['allen-intro-yes'].click();
  const events = p.queued().filter(args => args[0] === 'event');
  assert.equal(events.length, 2);
  assert.equal(events[0][1], 'tw-rfrlz-testvisit');
  assert.equal(events[1][1], 'tw-rfrlz-testintro');
  for (const event of events) assert.match(event[2].conversion_id, /^[0-9a-f-]{36}$/);
  assert.notEqual(events[0][2].conversion_id, events[1][2].conversion_id);
  const returning = page({ configured: true, stored: 'yes' }).queued().filter(args => args[0] === 'event');
  assert.equal(returning.length, 1);
  assert.equal(returning[0][1], 'tw-rfrlz-testvisit');
});
test('empty production event IDs do not emit events or generate conversion IDs', () => {
  const p = page();
  p.window.crypto.randomUUID = () => assert.fail('empty IDs must not generate conversion IDs');
  p.nodes['allen-intro-yes'].click();
  assert.deepEqual(p.queued(), [['config', 'rfrlz']]);
});
