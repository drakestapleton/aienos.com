#!/usr/bin/env node
// Verification-only real-browser oracle for the Omega site cutover (PR #122).
// It drives Chromium over the DevTools protocol with Node's built-in WebSocket:
// no browser automation package. Launch is CPU-only (no GPU, no software
// rasterizer). Every request leaving the served origin is failed by the
// browser before it reaches the network; the X loader is intercepted and
// answered locally, so this tests consent gating, not ingestion by X.
//
// node scripts/test-site-browser.mjs --base http://127.0.0.1:8000 [--chrome PATH] [--report FILE]
// Serve dist with scripts/serve-like-hub.py so HTML travels gzip-compressed as on the hub;
// the throttled perf pass measures transfer sizes.
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const args = Object.fromEntries(process.argv.slice(2).reduce((acc, v, i, all) => (v.startsWith('--') && acc.push([v.slice(2), all[i + 1]]), acc), []));
if (!args.base) { console.error('usage: test-site-browser.mjs --base URL [--chrome PATH] [--report FILE]'); process.exit(2); }
const BASE = new URL(args.base).origin;
const CHROME = args.chrome || 'google-chrome';
const LOADER = 'https://static.ads-twitter.com/uwt.js';
// Served by the live backend behind the edge, never by the static build; the
// pages must survive their absence without an exception. The GB10 sensor
// is an atomic edge file, with a separate expiry test for missing readings.
const LIVE_ONLY = ['/aien/api/', '/now/'];
const liveOnly = u => { const x = new URL(u); return x.origin === BASE && (x.pathname === '/live-soak.json' || LIVE_ONLY.some(p => x.pathname.startsWith(p))); };
// A site navigation bar, as opposed to in-page jump lists or chat controls.
const TOPNAV = '.navbar, .aien-nav, nav[aria-label="Primary navigation"], body > header nav';
const PAGES = ['/', '/network/', '/droids/', '/docs/droids/', '/blog/introducing-omega-droids/', '/benchmark/', '/classic/', '/omega/', '/machine/', '/discoveries/', '/learn/', '/aien/', '/engineer/', '/lab/', '/library/', '/contact/', '/privacy/', '/404.html'];
const DESTINATIONS = ['/classic/', '/omega/', '/machine/', '/discoveries/', '/learn/'];
const WIDTHS = [[1365, 900], [390, 844]];
// Lighthouse's simulated slow-4G mobile profile, applied as DevTools throttling:
// 150 ms RTT x 3.75 = 562.5 ms request latency, 1474.56 kbit/s down = 188743.68 B/s,
// 675 kbit/s up = 86400 B/s, CPU slowed 4x. Budgets are the web-vitals "good" limits.
const PERF = { latency: 562.5, down: 188743.68, up: 86400, cpu: 4, lcp: 2500, cls: 0.1 };
const PERF_PAGES = ['/', '/benchmark/', '/classic/', '/omega/', '/machine/', '/discoveries/', '/learn/'];
const pause = ms => new Promise(r => setTimeout(r, ms));
const failures = [];
const report = { base: BASE, pages: [], door: {}, consent: {}, perf: [] };
const fail = (where, what) => { failures.push(`${where}: ${what}`); };

const INIT = `(() => {
  const c = window.__chk = { csp: [], audio: 0, play: 0, lcp: 0, cls: 0 };
  addEventListener('securitypolicyviolation', e => c.csp.push(e.violatedDirective + ' ' + e.blockedURI));
  for (const k of ['AudioContext', 'webkitAudioContext']) {
    const A = window[k];
    if (A) window[k] = class extends A { constructor(...a) { super(...a); c.audio++; } };
  }
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function (...a) { c.play++; return play.apply(this, a); };
  try {
    new PerformanceObserver(l => { for (const e of l.getEntries()) { c.lcp = e.startTime; const n = e.element; c.lcpEl = (n ? n.tagName.toLowerCase() + (n.id ? '#' + n.id : '') + (n.className && typeof n.className === 'string' ? '.' + n.className.trim().split(/\\s+/).join('.') : '') : '?') + ' ' + e.size + 'px ' + (e.url || ''); } }).observe({ type: 'largest-contentful-paint', buffered: true });
    new PerformanceObserver(l => { for (const e of l.getEntries()) if (!e.hadRecentInput) c.cls += e.value; }).observe({ type: 'layout-shift', buffered: true });
  } catch (_) {}
})();`;

class Cdp {
  constructor(url) { this.ws = new WebSocket(url); this.id = 0; this.pending = new Map(); this.handlers = new Map(); }
  open() { return new Promise((res, rej) => { this.ws.onopen = res; this.ws.onerror = rej; this.ws.onmessage = e => this.recv(JSON.parse(e.data)); }); }
  recv(m) {
    if (m.id && this.pending.has(m.id)) {
      const { res, rej } = this.pending.get(m.id); this.pending.delete(m.id);
      m.error ? rej(new Error(`${m.error.message}`)) : res(m.result);
    } else if (m.sessionId && this.handlers.has(m.sessionId)) this.handlers.get(m.sessionId)(m);
  }
  send(method, params = {}, sessionId) {
    const id = ++this.id;
    this.ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }));
    return new Promise((res, rej) => this.pending.set(id, { res, rej }));
  }
}

function launch() {
  const dir = mkdtempSync(join(tmpdir(), 'site-browser-'));
  const proc = spawn(CHROME, ['--headless=new', '--disable-gpu', '--disable-software-rasterizer', '--no-first-run',
    '--no-default-browser-check', '--disable-extensions', '--disable-background-networking', '--disable-component-update',
    '--disable-sync', '--metrics-recording-only', '--autoplay-policy=no-user-gesture-required',
    `--user-data-dir=${dir}`, '--remote-debugging-port=0', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  return new Promise((res, rej) => {
    let err = '';
    proc.stderr.on('data', d => { err += d; const m = /DevTools listening on (ws:\S+)/.exec(err); if (m) res({ proc, dir, ws: m[1] }); });
    proc.on('exit', code => rej(new Error(`chrome exited ${code}: ${err.slice(-400)}`)));
  });
}

async function page(cdp, ctx, { width = 1365, height = 900, throttle = null } = {}) {
  const { targetId } = await cdp.send('Target.createTarget', { url: 'about:blank', browserContextId: ctx });
  const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });
  const s = (m, p) => cdp.send(m, p, sessionId);
  const st = { requests: [], offsite: [], errors: [], bad: [], bytes: 0, loaded: 0, loader: 0 };
  cdp.handlers.set(sessionId, async m => {
    const p = m.params;
    if (m.method === 'Fetch.requestPaused') {
      // Same-origin requests go through; the X loader is answered with a stub
      // that runs nothing; every other off-site request fails in the browser.
      if (new URL(p.request.url).origin === BASE) await s('Fetch.continueRequest', { requestId: p.requestId }).catch(() => {});
      else if (p.request.url === LOADER) {
        st.loader++;
        await s('Fetch.fulfillRequest', { requestId: p.requestId, responseCode: 200, responseHeaders: [{ name: 'Content-Type', value: 'text/javascript' }], body: Buffer.from('/* intercepted by test-site-browser */').toString('base64') }).catch(() => {});
      } else await s('Fetch.failRequest', { requestId: p.requestId, errorReason: 'BlockedByClient' }).catch(() => {});
    } else if (m.method === 'Network.requestWillBeSent') {
      const u = p.request.url; st.requests.push(u);
      if (/^https?:/.test(u) && new URL(u).origin !== BASE) st.offsite.push(u);
    } else if (m.method === 'Network.responseReceived') {
      if (p.response.status >= 400 && new URL(p.response.url).origin === BASE && !liveOnly(p.response.url)) st.bad.push(`${p.response.status} ${p.response.url}`);
    } else if (m.method === 'Network.loadingFinished') st.bytes += p.encodedDataLength;
    else if (m.method === 'Network.loadingFailed') {
      if (!p.canceled && p.blockedReason !== undefined) st.errors.push(`blocked ${p.blockedReason}`);
    } else if (m.method === 'Runtime.exceptionThrown') st.errors.push(`exception ${p.exceptionDetails.exception?.description || p.exceptionDetails.text}`.slice(0, 300));
    else if (m.method === 'Runtime.consoleAPICalled' && p.type === 'error') st.errors.push(`console ${p.args.map(a => a.value ?? a.description).join(' ')}`.slice(0, 300));
    else if (m.method === 'Log.entryAdded' && p.entry.level === 'error' && !(p.entry.url && liveOnly(p.entry.url))) st.errors.push(`log ${p.entry.text} ${p.entry.url || ''}`.slice(0, 300));
    else if (m.method === 'Page.loadEventFired') st.loaded++;
  });
  await s('Fetch.enable', { patterns: [{ urlPattern: 'http://*' }, { urlPattern: 'https://*' }] });
  await Promise.all([s('Page.enable'), s('Network.enable'), s('Runtime.enable'), s('Log.enable'), s('Accessibility.enable')]);
  await s('Network.setCacheDisabled', { cacheDisabled: true });
  await s('Page.addScriptToEvaluateOnNewDocument', { source: INIT });
  await s('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: width < 500 });
  if (throttle) {
    await s('Network.emulateNetworkConditions', { offline: false, latency: throttle.latency, downloadThroughput: throttle.down, uploadThroughput: throttle.up });
    await s('Emulation.setCPUThrottlingRate', { rate: throttle.cpu });
  }
  const evaluate = async expr => {
    const r = await s('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(`evaluate failed: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`);
    return r.result.value;
  };
  const go = async (path, settle = 1500) => {
    const before = st.loaded;
    await s('Page.navigate', { url: BASE + path });
    for (let i = 0; i < 600 && st.loaded === before; i++) await pause(50);
    if (st.loaded === before) throw new Error(`load timeout ${path}`);
    await pause(settle);
  };
  const reload = async (settle = 1500) => {
    const before = st.loaded;
    await s('Page.reload', { ignoreCache: true });
    for (let i = 0; i < 600 && st.loaded === before; i++) await pause(50);
    await pause(settle);
  };
  const key = async k => {
    const code = k === 'Escape' ? 27 : 13;
    await s('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: k, code: k, windowsVirtualKeyCode: code });
    await s('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code: k, windowsVirtualKeyCode: code });
    await pause(400);
  };
  const click = async selector => {
    const box = await evaluate(`(() => { const e = document.querySelector(${JSON.stringify(selector)}); if (!e) return null; e.scrollIntoView({block:'center',behavior:'instant'}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
    if (!box) throw new Error(`no element ${selector}`);
    for (const type of ['mousePressed', 'mouseReleased']) await s('Input.dispatchMouseEvent', { type, x: box[0], y: box[1], button: 'left', clickCount: 1 });
    await pause(600);
  };
  const axUnnamed = async () => {
    const { nodes } = await s('Accessibility.getFullAXTree');
    return nodes.filter(n => !n.ignored && ['button', 'link', 'textbox', 'checkbox', 'combobox'].includes(n.role?.value) && !(n.name?.value || '').trim())
      .map(n => `${n.role.value}#${n.backendDOMNodeId}`);
  };
  const close = () => cdp.send('Target.closeTarget', { targetId });
  return { s, st, evaluate, go, reload, key, click, axUnnamed, close };
}

const VISIBLE = `const shown = e => !!e && e.checkVisibility({ visibilityProperty: true }) && e.getBoundingClientRect().width > 0 && e.getBoundingClientRect().height > 0;`;
// The checks the 2026-10-22 /omega/ Lighthouse run failed (ledger L501), read from the rendered page.
// misnamed(): an aria-labelled link or button whose shown text, its shown text nodes joined with
// nothing between them as axe's label-content-name-mismatch reads it, is not inside its label.
// evidence(): every link in <main> is shown; a closed <details> only collapses it. Contrast stays
// with Lighthouse: scroll-reveal opacity and gradient backgrounds defeat a computed-style estimate.
const A11Y = `
const squash = t => t.replace(/\\s+/g, ' ').trim().toLowerCase();
const ownText = e => { let t = ''; const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
  for (let n = w.nextNode(); n; n = w.nextNode()) { const p = n.parentElement;
    if (p && shown(p) && !p.closest('[aria-hidden="true"]')) t += n.data; }
  return squash(t); };
const misnamed = () => [...document.querySelectorAll('a[aria-label], button[aria-label]')].filter(shown)
  .filter(e => { const t = ownText(e); return t && !squash(e.getAttribute('aria-label')).includes(t); })
  .map(e => e.outerHTML.slice(0, 120));
const evidence = () => { const links = [...document.querySelectorAll('main a[href]')];
  const out = { links: links.length, collapsed: 0, hidden: [] };
  for (const a of links) if (!shown(a)) { if (a.closest('details:not([open])')) out.collapsed++; else out.hidden.push(a.href); }
  return out; };`;

async function withContext(cdp, fn) {
  const { browserContextId } = await cdp.send('Target.createBrowserContext', { disposeOnDetach: true });
  try { return await fn(browserContextId); } finally { await cdp.send('Target.disposeBrowserContext', { browserContextId }).catch(() => {}); }
}

// The comparison fills the opening viewport. A vertical swipe through it must
// still scroll the page without moving the divider, even off the center line.
async function compareByTouch(p, where, width, height) {
  const value = () => p.evaluate("document.getElementById('nx-split').valueAsNumber");
  const swipe = async (x, y, dx, dy) => {
    for (let i = 0; i <= 12; i++) {
      await p.s('Input.dispatchTouchEvent', {
        type: i ? 'touchMove' : 'touchStart',
        touchPoints: [{ x: x + dx * i / 12, y: y + dy * i / 12 }]
      });
      await pause(23);
    }
    await p.s('Input.dispatchTouchEvent', {type: 'touchEnd', touchPoints: []});
    await pause(160);
  };
  await p.s('Emulation.setTouchEmulationEnabled', {enabled: true});
  try {
    const y = await p.evaluate("document.querySelector('.nx-knob').getBoundingClientRect().top + 20");
    await swipe(width / 2, y, width / 4, 0);
    if (Math.abs(await value() - 75) > 2) fail(where, 'sideways drag did not reveal the centralized view');
    await p.click('label[for="nt-split"]');
    await p.evaluate("scrollTo({top:0,behavior:'instant'})");
    await swipe(width * .27, height * .59, 0, -height * .29);
    if (await value() !== 50 || await p.evaluate('scrollY') < 80)
      fail(where, 'vertical swipe must scroll without moving the slider');
  } finally {
    await p.s('Emulation.setTouchEmulationEnabled', {enabled: false});
  }
}

async function pagePass(cdp) {
  for (const [width, height] of WIDTHS) for (const path of PAGES) await withContext(cdp, async ctx => {
    const where = `${path} @${width}`;
    const p = await page(cdp, ctx, { width, height });
    await p.go(path);
    const dom = await p.evaluate(`(() => { ${VISIBLE} ${A11Y}
      const nav = [...document.querySelectorAll(${JSON.stringify(TOPNAV)})].filter(shown).length;
      return { lang: document.documentElement.lang, mains: document.querySelectorAll('main').length,
        h1: [...document.querySelectorAll('h1')].length, overflow: document.documentElement.scrollWidth - innerWidth,
        nav, index: !!document.querySelector('details.site-index'),
        imgNoAlt: [...document.images].filter(i => !i.hasAttribute('alt')).map(i => i.src).slice(0, 5),
        csp: window.__chk.csp, audio: window.__chk.audio, play: window.__chk.play, twq: typeof window.twq,
        misnamed: misnamed(), evidence: ${JSON.stringify(path)} === '/omega/' ? evidence() : null };
    })()`);
    const unnamed = await p.axUnnamed();
    const row = { path, width, ...dom, unnamed, offsite: p.st.offsite, bad: p.st.bad, errors: p.st.errors };
    report.pages.push(row);
    if (!dom.lang) fail(where, 'html lang missing');
    if (dom.mains !== 1) fail(where, `${dom.mains} main elements`);
    if (dom.h1 < 1) fail(where, 'no h1');
    if (dom.overflow > 1) fail(where, `horizontal overflow ${dom.overflow}px`);
    if (dom.imgNoAlt.length) fail(where, `img without alt ${dom.imgNoAlt.join(' ')}`);
    if (unnamed.length) fail(where, `unnamed controls ${unnamed.slice(0, 5).join(' ')}`);
    if (dom.misnamed.length) fail(where, `aria-label without its visible text ${dom.misnamed.slice(0, 3).join(' ')}`);
    if (['/', '/network/', '/omega/', '/lab/', '/droids/'].includes(path)) {
      const restored = await p.evaluate(`(() => {
        const link = document.querySelector('.aien-header a.aien-brand[href="/"]');
        const mark = link?.querySelector('.aien-brand-mark svg');
        const label = link?.querySelector('.aien-brand-name');
        const box = mark?.getBoundingClientRect();
        return !!box && box.width >= 16 && box.width <= 24 && box.top >= 0 &&
          box.bottom <= innerHeight && !!mark.querySelector('path') && !!mark.querySelector('circle') &&
          label?.innerText === 'AienOS' && label.getBoundingClientRect().width > 0 &&
          link.getBoundingClientRect().height >= 44;
      })()`);
      if (!restored) fail(where, 'header needs the small AienOS symbol and home link');
    }
    if (path === '/') {
      const networkName = await p.evaluate(`(() => {
        const name = document.querySelector('#network .nt-brand abbr');
        const full = document.querySelector('#network .nt-over');
        const r = name?.getBoundingClientRect();
        return name?.textContent === 'AIEN' && name.title === 'Artificial Intelligence Engineering Network' &&
          full?.textContent === name.title && scrollY === 0 && r.top >= 0 && r.bottom <= innerHeight &&
          r.width > 0 && r.left >= 0 && r.right <= innerWidth;
      })()`);
      if (!networkName) fail(where, 'AIEN must appear with its full name in the opening viewport');
      const home = await p.evaluate(`(() => { ${VISIBLE}
        const cw = document.documentElement.clientWidth;
        const rect = sel => { const e = document.querySelector(sel); if (!e || !shown(e)) return null; const r = e.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width }; };
        const more = rect('.aien-nav-more-button');
        const droids = rect('.aien-nav-primary a.aien-nav-strand');
        const ask = rect('.aien-nav-reach a.aien-nav-ask');
        const hero = ['.om-hero-in', '.om-pill-top', '.om-hero h1', '.om-cta-row', '.om-inst'].map(sel => {
          const r = rect(sel);
          return r ? (r.left + r.right - cw) / 2 : null;
        });
        const pill = document.querySelector('.om-pill-top')?.textContent || '';
        const h1 = document.querySelector('.om-hero h1')?.textContent || '';
        const ctas = [...document.querySelectorAll('.om-cta-row a')].map(a => a.textContent.trim());
        const tabs = [...document.querySelectorAll('.om-seg label')].map(l => l.textContent.trim());
        const archive = document.querySelector('.om-p1 a[download]')?.href;
        const command = document.getElementById('ai-c1')?.textContent;
        return { more, droids, ask, hero, pill, h1, ctas, tabs, archive, command };
      })()`);
      if (!home.pill.includes('Pure Seeded Omega') || home.h1.trim() !== 'Omega, the language of Open Intelligence.')
        fail(where, 'homepage hero copy mismatch ' + JSON.stringify({ pill: home.pill, h1: home.h1 }));
      if (home.ctas.length !== 3 || !home.ctas[0].includes('Meet Omega Droids') || home.ctas[1] !== 'Ask Aien' || home.ctas[2] !== 'Try in browser')
        fail(where, 'homepage CTA buttons mismatch ' + JSON.stringify(home.ctas));
      if (home.tabs.length !== 4) fail(where, 'homepage install tabs mismatch ' + JSON.stringify(home.tabs));
      if (!/^https:\/\/github\.com\/drakestapleton\/omega-compiler\/releases\/download\/v[0-9.]+\/omega-compiler-[0-9.]+-macos-arm64\.tar\.gz$/.test(home.archive)
          || home.command !== 'curl -fLO ' + home.archive)
        fail(where, 'The Mac command and direct archive link must match');
      if (home.hero.some(x => x === null || Math.abs(x) > 2))
        fail(where, 'homepage hero centering offsets ' + JSON.stringify(home.hero));
      if (width >= 720) {
        if (!home.more || !home.droids || !home.ask ||
            !(home.more.right <= home.droids.left + 1 && home.droids.right <= home.ask.left + 1) ||
            Math.abs(home.more.top - home.droids.top) > 10 || Math.abs(home.droids.top - home.ask.top) > 10)
          fail(where, 'nav order More -> Droids -> Ask Aien failed ' + JSON.stringify({ more: home.more, droids: home.droids, ask: home.ask }));
      } else if (!home.more || home.droids || home.ask) {
        fail(where, 'mobile nav collapse failed ' + JSON.stringify({ more: home.more, droids: home.droids, ask: home.ask }));
      }
    }
    if (path === '/' || path === '/benchmark/') {
      if (!await p.evaluate('!!document.querySelector(\'.aien-nav-panel a[href="/network/"]\')'))
        fail(where, 'missing GPU network menu link');
    }
    if (path === '/' || path === '/network/') {
      if (path === '/network/') {
        const split = await p.evaluate(`(() => {
          const slider = document.querySelector('#nx-split');
          const bar = document.querySelector('#futures .nx-rail')?.getBoundingClientRect();
          const labels = ['nt-closed','nt-open'].map(s=>document.querySelector('label[for="'+s+'"]')?.getBoundingClientRect());
          return !!slider && slider.type==='range' && !slider.hidden && slider.value==='50' && scrollY===0 &&
            labels.every(r=>r && r.top>=0 && r.bottom<=innerHeight && r.width>=44 && r.height>=44) &&
            bar && Math.abs(bar.left+bar.width/2-document.documentElement.clientWidth/2)<2 &&
            document.querySelector('#futures h1').textContent.includes('Choose a future');
        })()`);
        if (!split) fail(where,'Network must open on two visible futures divided at the center');
        if (width === 390) await compareByTouch(p, where, width, height);
        await p.evaluate("document.querySelector('#network canvas').scrollIntoView({block:'center',behavior:'instant'})");
        await pause(160);
      }
      const opening = await p.evaluate(`(() => {
        const stage = document.querySelector('#network canvas');
        const r = stage?.getBoundingClientRect();
        return !!r && ${path === '/' ? 'scrollY === 0' : 'true'} && r.top >= 0 && r.bottom <= innerHeight && r.width > 200 &&
          document.querySelector('#network .nt-motto')?.textContent === 'Keep power in human hands.';
      })()`);
      if (!opening) fail(where, '4D network and human choice headline must fit the viewport');
      const companies = await p.evaluate(`(() => {
        if (document.querySelector('#network [data-chips], #network .nt-chips')) return [];
        const canvas = document.querySelector('#network canvas');
        const ctx = canvas.getContext('2d');
        const scale = Math.min(canvas.width / 520, canvas.height / 460);
        return [...document.querySelectorAll('#nt-nodes > g')].map(node => {
          const {e,f} = node.transform.baseVal.getItem(0).matrix;
          const x = canvas.width/2 + (e-260)*scale, y = canvas.height/2 + (f-230)*scale;
          const [r,g,b] = ctx.getImageData(x,y,1,1).data;
          const pixel = '#' + [r,g,b].map(v => v.toString(16).padStart(2,'0')).join('');
          const name = node.querySelector('text').textContent;
          return pixel === node.getAttribute('color') && canvas.getAttribute('aria-label').includes(name)
            ? name : 'missing ' + name;
        }).sort();
      })()`);
      if (companies.join(',') !== 'AMD,AWS,Apple,Arm,Google,IBM,Intel,MediaTek,Microsoft,NVIDIA,Qualcomm,Samsung')
        fail(where, 'expected twelve labeled company colors on one structure, got '+companies.join(', '));
    }
    if (path === '/network/') {
      if (!await p.evaluate(`document.querySelector('.nt-actions a[href="/call-to-humanity/"]')?.textContent.includes('See the call to humanity')`))
        fail(where, 'missing Call to Humanity link');
      for (const [choice, value] of [['closed',100],['open',0],['split',50]]) {
        await p.click('label[for="nt-' + choice + '"]');
        const state = await p.evaluate(`(() => {
          const slider=document.querySelector('#nx-split');
          const mask=document.querySelector('#futures .central');
          return [slider.valueAsNumber, slider.getAttribute('aria-valuetext'),
            getComputedStyle(mask).clipPath, document.getElementById('nt-${choice}').checked];
        })()`);
        if(state[0]!==value || state[1]!==value+'% centralized, '+(100-value)+'% decentralized' ||
           !state[3] || state[2]==='none') fail(where,'incorrect comparison at '+choice+': '+JSON.stringify(state));
      }
      await p.evaluate("document.querySelector('#nx-split').focus({preventScroll:true})");
      for (const type of ['rawKeyDown','keyUp'])
        await p.s('Input.dispatchKeyEvent',{type,key:'ArrowRight',code:'ArrowRight',windowsVirtualKeyCode:39});
      if(await p.evaluate("document.querySelector('#nx-split').valueAsNumber")!==51) fail(where,'keyboard must move the divider');
      await p.click('label[for="nt-split"]');
      await p.evaluate("document.querySelector('#futures').scrollIntoView({behavior:'instant'})");
      if (width === 390 && !await p.evaluate(`(() => {
        const switcher = document.querySelector('.nt-fork').getBoundingClientRect();
        const action = document.querySelector('.nt-intro .nt-primary').getBoundingClientRect();
        return switcher.top >= 0 && switcher.bottom < action.top && action.bottom <= innerHeight;
      })()`)) fail(where, 'mobile scene selector and primary link should fit the opening viewport');
      const scenes = await p.evaluate(`[...document.querySelectorAll('.nt-intro picture img')].map(el=>el.currentSrc)`);
      if (scenes.length !== 2 || scenes[0] === scenes[1] || !scenes[1].includes('network-complex'))
        fail(where, 'two different future landscapes required');
      const selected = () => p.evaluate(`[...document.querySelectorAll('.nt-result')].filter(e => e.getClientRects().length).map(e => e.innerText).join(' ')`);
      const short = await selected();
      await p.click('label[for="nt-long"]');
      const long = await selected();
      await p.click('label[for="nt-short"]');
      if (!short.includes('All 64 token IDs matched') || short.includes('11078') ||
          !['token 176', '11078', '8543'].every(id => long.includes(id)) || long.includes('All 64') ||
          await selected() !== short)
        fail(where, 'GPU prompt comparison must show one recorded result at a time');
    }
    if (path === '/lab/') {
      const offset = await p.evaluate(`['.lab-hero', '.lab-kicker', '.lab-hero h1', '.lab-lead', '.lab-cta', '.lab-overview .lab-omega', '.lab-fact'].map(selector => {
        const box = document.querySelector(selector)?.getBoundingClientRect();
        return box?.width ? (box.left + box.right - document.documentElement.clientWidth) / 2 : null;
      })`);
      if (offset.some(x => x === null || Math.abs(x) > 1)) fail(where, 'Lab centering offsets ' + JSON.stringify(offset));
    }
    if (path === '/droids/') {
      const story = await p.evaluate(`(() => {
        const q = s => document.querySelector(s);
        const orchard = q('.drd-grove img'), campus = q('.drd-town img');
        const picture = orchard?.getBoundingClientRect();
        const facts = q('.drd-evidence')?.textContent || '';
        const sources = [...document.querySelectorAll('.drd-evidence a')].map(a => a.hostname);
        const controls = [...document.querySelectorAll('.drd-path a')];
        return {
          orchard: orchard?.naturalWidth && picture.top < innerHeight && orchard.currentSrc.includes('hive-orchard'),
          campus: campus?.src.includes('campus-at-dusk') && q('.drd-photo figcaption')?.textContent.includes('fictional'),
          lead: controls.length === 2 && controls.every(a => q(a.hash) && a.getBoundingClientRect().bottom <= innerHeight),
          evidence: q('.drd-question')?.textContent.endsWith('?') &&
            [...document.querySelectorAll('.drd-fact, .drd-question')].every(e => e.scrollWidth <= e.clientWidth + 1) &&
            ['2030 projection','11.8%','2023 estimate','66 billion','2 a.m.'].every(x => facts.includes(x))
            && ['www.energy.gov','indico.bnl.gov','rga.lis.virginia.gov'].every(h => sources.includes(h))
            && [...document.querySelectorAll('.drd-evidence a')].map(a => a.hash).join() === '#page=10,#page=23,#page=12',
          social: q('meta[property="og:image"]')?.content.includes('/assets/hive-orchard-share.jpg'),
          legacy: !!q('.drd-fly, .drd-bot, img[src*="omega-droids-"], img[src*="droids/droid.svg"]'),
          guide: !!q('#inside-the-hive #omega-guide') && !!q('#science-council') && !!q('#verify-vs-not-run'),
          formatWidth: q('[aria-labelledby="fmt-cap"]').scrollWidth - q('[aria-labelledby="fmt-cap"]').clientWidth,
        };
      })()`);
      if (!story.orchard || !story.campus || !story.social || story.legacy || !story.lead || !story.evidence || !story.guide || story.formatWidth > 1)
        fail(where, 'Droid story or local impacts ' + JSON.stringify(story));
      await p.click('.drd-path a[href="#why-droids"]');
      if (!await p.evaluate("location.hash==='#why-droids' && document.querySelector('#why-droids-title').getBoundingClientRect().top < innerHeight"))
        fail(where, 'data center link did not reach the neighborhood');
      await p.click('.drd-ask summary');
      if (!await p.evaluate("document.querySelectorAll('.drd-ask[open] li').length===3"))
        fail(where, 'public meeting questions must open');
    }
    if (path === '/library/') {
      const library = await p.evaluate(`(() => {
        const crest = document.querySelector('.owl-crest')?.getBoundingClientRect();
        const parts = ['.owl-crest', '.owl-kicker', '.owl-hero h1', '.owl-lead', '.owl-stats'];
        return { size: crest?.width, misplaced: parts.filter(selector => {
          const el = document.querySelector(selector);
          const rect = el?.getBoundingClientRect();
          return !rect?.width || Math.abs(rect.left + rect.right - document.documentElement.clientWidth) > 2 ||
            (el.matches('h1,p') && getComputedStyle(el).textAlign !== 'center');
        }) };
      })()`);
      if (library.misplaced.length) fail(where, 'Library alignment ' + library.misplaced.join(', '));
      const expected = Math.max(124, Math.min(width * 0.15, 148));
      if (Math.abs(library.size - expected) > 1) fail(where, 'Library crest width ' + library.size);
    }
    if (dom.evidence) {
      if (!dom.evidence.links) fail(where, 'no evidence links in main');
      if (dom.evidence.hidden.length) fail(where, `hidden evidence links ${dom.evidence.hidden.slice(0, 3).join(' ')}`);
    }
    if (dom.csp.length) fail(where, `CSP violations ${dom.csp.join('; ')}`);
    if (dom.audio || dom.play) fail(where, `sound started on load (AudioContext ${dom.audio}, play ${dom.play})`);
    if (dom.twq !== 'undefined') fail(where, 'window.twq defined before consent');
    if (p.st.offsite.length) fail(where, `off-site requests before consent ${p.st.offsite.slice(0, 3).join(' ')}`);
    if (p.st.bad.length) fail(where, `HTTP errors ${p.st.bad.slice(0, 3).join(' ')}`);
    if (p.st.errors.length) fail(where, `errors ${p.st.errors.slice(0, 3).join(' | ')}`);
    if (['/', '/network/', '/omega/', '/lab/', '/droids/'].includes(path)) {
      await p.evaluate("document.querySelector('#omega-guide').scrollIntoView({block:'center',behavior:'instant'})");
      for (let i = 0; i < 40 && !await p.evaluate("!!document.querySelector('#omega-guide.lv-ready')"); i++)
        await pause(50);
      await p.click('.lv [data-part="2"]');
      if (!await p.evaluate("document.querySelector('.lv-story').dataset.step==='2' && document.querySelector('.lv-story li:last-child').getClientRects().length>0"))
        fail(where, 'last guide step did not appear');
      await p.click('.lv-expand');
      if (!await p.evaluate("!!document.querySelector('.lv-dialog[open] canvas.lv-art') && document.querySelector('.lv-dismiss')===document.activeElement"))
        fail(where, 'the inspector must contain the scene and focus its close button');
      if (width === 390) {
        await p.s('Emulation.setDeviceMetricsOverride', {width: height, height: width, deviceScaleFactor: 1, mobile: true});
        await pause(180);
        const wide = await p.evaluate(`(() => {
          const frame = document.querySelector('.lv-dialog .lv-art').getBoundingClientRect();
          const slider = document.querySelector('.lv-dialog .lv-slider').getBoundingClientRect();
          return frame.height > innerHeight / 2 && frame.right <= slider.left && slider.bottom <= innerHeight;
        })()`);
        if (!wide) fail(where, 'landscape inspector should keep the controls beside the scene');
        await p.s('Emulation.setDeviceMetricsOverride', {width, height, deviceScaleFactor: 1, mobile: true});
        await pause(180);
      }
      await p.click('.lv-dismiss');
      await pause(80);
      if (!await p.evaluate("document.querySelector('.lv-expand')===document.activeElement && !!document.querySelector('figure.lv .lv-art')"))
        fail(where, 'closing the inspector must return the scene and focus');
    }
    if (path === '/' && !dom.nav) fail(where, 'readable homepage navigation is missing');
    if (DESTINATIONS.includes(path)) {
      if (!dom.nav) fail(where, 'restored Turing navigation is missing');
      if (!dom.index) fail(where, 'quiet site index missing');
    }
    await p.close();
  });
}

// The offline edition is a recording. Changing source or recorded results
// requires fresh Pi captures with the same certificate bytes.
function recordedFixtures() {
  const read = file => readFileSync(new URL('../'+file,import.meta.url),'utf8');
  const hash = value => createHash('sha256').update(value).digest('hex');
  const data = read('om/site/front-data.om');
  const pins = {
    proof:'ebf1d4ae0abb4aad0a76b80d4869836304ec559c9589b0181a7b28b4ba7d5d1f',
    gold:'0e99fa04eeeec61bcd2a01b512439eaf61844368b6d097e32c73b71aeb14b1ba',
    bounds:'fb3a028de9936341808780b45e2f2115af31234173bf30002ce012f1ac5fd199',
    emit:'3d844515fe3180d2c2a279dd76bec8c66fd7d41d34c1f9ebdab108322344a72d'
  };
  for(const [name,digest] of Object.entries(pins)){
    const code = JSON.parse(data.split('\n').find(x=>x.startsWith('text fd'+name+' ')).split(' ').slice(2).join(' '));
    if(hash(code)!==digest)fail('preview',name+' differs from recorded input');
  }
  const src=JSON.parse(read('om/preview/pack.om').match(/^text mrec (.+)$/m)[1]);
  const records=JSON.parse(src.slice(src.indexOf('{'),src.lastIndexOf('}')+1));
  if(hash(JSON.stringify(records))!=='9f2cc671df6c32146a776f354430e80805f2cf17ca81c91da5ac8d7f26e7dfd5')
    fail('preview','unexpected recording, recapture the five cases');
  return records;
}

// Browser oracle only. A static build has no Pi. Test the real request bytes
// and a refused transport without executing a visitor program in a test run.
async function productPass(cdp) {
  await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, { width: 390, height: 844 });
    await p.s('Page.addScriptToEvaluateOnNewDocument', { source: `
      window.requestsToPi=[];
      window.testRecords=${JSON.stringify(recordedFixtures())};
      window.fixtureMode=false;
      const start=Date.now();
      const at=lag=>new Date(start-lag).toISOString();
      window.sample={last_tick_utc:at(960000),status:'RUNNING',mode:'NOMINAL',temp_c:51.2,ticks:2,
        xid_delta:0,nvidia_mods:0,alerts_emitted:0,elapsed_hours:1,target_hours:72,progress_pct:1,
        down_nodes:'0/6',merkle_root:'a'.repeat(64)};
      window.changeSample=(lag,fields)=>new Promise(done=>{
        sample={...sample,last_tick_utc:at(lag),...fields};
        dispatchEvent(new Event('online'));
        setTimeout(done,30);
      });
      const get=window.fetch.bind(window);
      window.fetch=(url,init)=>{
        if(url==='/live-soak.json')return Promise.resolve(Response.json(sample));
        if(url!=='/omega/compile/api')return get(url,init);
        const req=JSON.parse(init.body);
        window.requestsToPi.push(req);
        if(fixtureMode){
          const key=req.stdin===requestsToPi[1].stdin?'proof':'flipped';
          return Promise.resolve(Response.json({stage:'run',compile_rc:0,...testRecords[key]}));
        }
        return Promise.reject(Error('No Pi in static test'));
      };
    ` });
    await p.go('/benchmark/');
    const read = selector => p.evaluate('document.querySelector('+JSON.stringify(selector)+').textContent');
    if (await p.evaluate('requestsToPi.length')) fail('front door','automatic compiler submission');
    if(await read('#soak-status')!=='Snapshot') fail('sensor','initial stale reading');
    for (const [age,fields,label] of [
      [6000,{},'Live'], [10000,{},'Snapshot'], [5000,{},'Live'],
      [4000,{temp_c:null},'Snapshot'], [3000,{temp_c:51.2,xid_delta:1},'Check status'],
      [2000,{xid_delta:0},'Live'], [-60000,{},'Snapshot']
    ]){
      await p.evaluate('changeSample('+age+','+JSON.stringify(fields)+')');
      if(await read('#soak-status')!==label)fail('sensor','expected '+label+' after '+age+'ms fixture');
    }
    if(await read('[data-verdict=NOT_RUN]')!=='Not run' ||
       !(await read('.tablebox')).includes('40.02') || !(await read('.tablebox')).includes('71.03'))
      fail('benchmark','check H200 122B status and AMD interval rates');
    for (const key of ['nv','amd','gb','cpu']) {
      await p.click('[data-term="'+key+'"]');
      const expected = {nv:'launch_nv_moe',amd:'launch_amd_moe',gb:'q36-serve',cpu:'replay.json'};
      if (!(await read('#t-cmd')).includes(expected[key])) fail('terminal',key);
      if (key !== 'cpu' && !(await p.evaluate('document.getElementById("t-run").hash') === '#gpu-'+key))
        fail('hardware link',key);
    }
    await p.click('[data-replay]');
    if (await read('#step-num') !== '64 / 64' || !(await read('#replay-state')).includes('Recorded IDs only'))
      fail('replay','expected recorded data and a visible offline warning');
    await p.click('[data-stream="l"]');
    if (await read('#step-num') !== '176 / 256' || await read('#id-nv') !== '11078' || await read('#id-amd') !== '8543')
      fail('replay','first mismatch is missing');
    await p.click('[data-format="w4"]');
    if (!(await read('#charts')).includes('67.47') || !(await read('#b-note')).includes('Different precisions'))
      fail('benchmarks','cross-precision warning missing');
    for (const key of ['nv','amd','gb']) {
      await p.click('[data-compare="'+key+'"]');
      if (!(await read('#charts')).includes({nv:'102.475',amd:'39.523',gb:'51.19'}[key]))
        fail('benchmarks',key);
    }
    for (const key of [0,1,2,3]) {
      await p.click('[data-layer="'+key+'"]');
      if (!(await read('#layer-commit')).includes(['omega-mv','omega-evidentia','omega-mv','omega-loom'][key]))
        fail('architecture',String(key));
    }
    await p.click('#execute');
    await p.click('#flip');
    const sample = await p.evaluate(`(() => {
      const [comparison,original,mutation] = requestsToPi;
      const altered = [...original.stdin].map((x,i)=>x===mutation.stdin[i]?-1:i).filter(i=>i>=0);
      return {calls:requestsToPi.length, same:original.code===mutation.code, size:original.stdin.length,
        altered, from:original.stdin.slice(784,786), to:mutation.stdin.slice(784,786)};
    })()`);
    if (sample.calls!==3 || !sample.same || sample.size!==1040 || sample.altered.join()!=='785' ||
        sample.from!=='01' || sample.to!=='00' || await read('#lab-status') !== 'No run confirmed')
      fail('tamper',JSON.stringify(sample));
    await p.evaluate('window.fixtureMode=true');
    await p.click('#flip');
    if(!(await read('#lab-status')).includes('ACCEPTED · rc=0'))fail('proof','expected accepted recording');
    await p.click('#flip');
    if(!(await read('#lab-status')).includes('REJECTED · tamper detected · rc=61'))fail('proof','expected rejected recording');
    await p.s('Page.navigate', { url: 'about:blank' });
    await pause(100);
    await p.go('/benchmark/#gpu-amd');
    if (!(await read('#c-gpu')).includes('run-m11-amd.sh')) fail('launch','direct AMD link opened the wrong harness');
    await p.click('[data-run="gb"]');
    if (!(await read('#c-gpu')).includes('stock-spark-verify.sh')) fail('launch','Spark harness missing');
    for(const fmt of ['fp8','w4','fp8']){
      await p.click('[data-format="'+fmt+'"]');
      if(!(await read('#c-gpu')).includes('--mode '+fmt))fail('launch','wrong precision '+fmt);
    }
    if (p.st.errors.length || p.st.offsite.length) fail('front door',JSON.stringify([p.st.errors,p.st.offsite]));
    report.frontDoor=sample;
    await p.close();
  });
}

async function doorPass(cdp) {
  const door = report.door;
  await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx);
    await p.go('/aien/', 1500);
    door.aien = await p.evaluate(`(() => { ${VISIBLE}
      return { root: shown(document.getElementById('allen')), form: shown(document.getElementById('allen-form')),
        input: shown(document.getElementById('allen-input')), ready: document.getElementById('allen')?.dataset.ready,
        classic: !!document.querySelector('a[href="/classic/"]'), x: !!document.querySelector('a[href="https://x.com/drakestapleton"]') }; })()`);
    if (!door.aien.root || !door.aien.form || !door.aien.input || door.aien.ready !== 'true' || !door.aien.classic || !door.aien.x)
      fail('aien-chat', `clean /aien/ chat missing controls (${JSON.stringify(door.aien)})`);
    await p.go('/', 1500);
    await p.click('[data-aien-open]');
    await pause(200);
    door.drawer = await p.evaluate(`(() => { const d=document.getElementById('aien-drawer'); return { open: !!d?.open, input: !!document.getElementById('aien-d-input') }; })()`);
    if (!door.drawer.open || !door.drawer.input) fail('aien-drawer', `homepage Ask Aien drawer did not open (${JSON.stringify(door.drawer)})`);
    // Exercise real inference with all transport disabled after the static worker loads.
    // The offline fallback offers manual navigation, never an inferred source.
    await p.evaluate("window.AienGuide.ask('hello')");
    await p.s('Network.emulateNetworkConditions', { offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0 });
    try {
      const ask = async question => p.evaluate(`(async () => {
        document.getElementById('aien-d-input').value = ${JSON.stringify(question)};
        document.getElementById('aien-d-form').requestSubmit();
        for (let i = 0; i < 140 && document.getElementById('aien-d-send').disabled; ++i)
          await new Promise(resolve => setTimeout(resolve, 50));
        return document.querySelector('#aien-d-answer a.ag-source')?.getAttribute('href') || '';
      })()`);
      if (await ask('How do I install omc on my Mac?') !== '/docs/install/#aien-guide') fail('guide', 'offline installation question');
      if (await ask('What next?') !== '/docs/quickstart/#aien-guide') fail('guide', 'offline follow-up');
      if (await ask('How does the science council work?') !== '/droids/#aien-guide') fail('guide', 'offline Droid question');
      if (await ask('Where can I buy ice cream?')) fail('guide', 'expected abstention outside the site');
      if (p.st.requests.some(url => url.includes('/aien/api/'))) fail('guide', 'unexpected server inference or telemetry');
    } finally {
      await p.s('Network.emulateNetworkConditions', { offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    }
    await p.key('Escape');
    await pause(150);
    const closed = await p.evaluate(`!document.getElementById('aien-drawer')?.open`);
    if (!closed) fail('aien-drawer', 'Escape did not close Ask Aien drawer');
    door.errors = p.st.errors; door.offsite = p.st.offsite;
    if (p.st.errors.length) fail('aien-chat', `errors ${p.st.errors.slice(0, 3).join(' | ')}`);
    await p.close();
  });
}

async function consentPass(cdp) {
  for (const saved of ['yes', 'no']) await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx);
    await p.s('Page.addScriptToEvaluateOnNewDocument', {source:`localStorage.setItem('aien-allen-intro-consent',${JSON.stringify(saved)});`});
    for (const path of ['/','/contact/','/privacy/','/aien/']) {
      await p.go(path);
      const state = await p.evaluate(`({dialog:!!document.getElementById('aien-allen-intro'), loader:[...document.scripts].some(s=>s.src.endsWith('/js/allen-intro.js')), pixel:typeof window.twq})`);
      if (state.dialog || state.loader || state.pixel !== 'undefined' || p.st.loader || p.st.offsite.length)
        fail('removed popup '+path, JSON.stringify(state));
    }
    await p.close();
  });
}

async function networkPass(cdp) {
  await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, {width:3840,height:2160});
    await p.s('Emulation.setEmulatedMedia', {features:[{name:'prefers-reduced-motion',value:'reduce'}]});
    await p.go('/network/');
    await p.evaluate("document.querySelector('#nt-stage').scrollIntoView({block:'center'})");
    await pause(180);
    const frame = () => p.evaluate(`document.querySelector('#nt-stage canvas').toDataURL()`).then(data => createHash('sha256').update(data).digest('hex'));
    const still = await frame();
    await pause(250);
    if (still !== await frame() || !await p.evaluate("document.querySelector('#nt-play').textContent === 'Play'"))
      fail('network', 'motion started with reduced motion enabled');
    await p.click('#nt-play');
    if (still === await frame()) fail('network','play did not advance the scene');
    await p.click('#nt-play');
    await p.click('#nt-full');
    const expanded = await p.evaluate(`(() => {
      const c = document.querySelector('#nt-theatre[open] canvas');
      return c && [c.width,c.height];
    })()`);
    if (String(expanded) !== '3840,2160') fail('network','UHD canvas size '+expanded);
    await p.key('Escape');
    if (!await p.evaluate("!document.querySelector('#nt-theatre').open && document.activeElement.id==='nt-full'"))
      fail('network','keyboard close did not restore focus');
    await p.close();
  });
}

async function restoredHomePass(cdp) {
  for (const scripts of [true, false]) await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, {width:390,height:844});
    if (!scripts) await p.s('Emulation.setScriptExecutionDisabled', {value:true});
    else await p.s('Page.addScriptToEvaluateOnNewDocument', {source:`localStorage.setItem('aienos-site-mode','allen');localStorage.setItem('aienos-intro-seen','1');`});
    await p.go('/');
    if (scripts) await p.key('Escape');
    const state = await p.evaluate(`(() => { ${VISIBLE}
      return {path:location.pathname, door:!!document.getElementById('site-door'),
        main:shown(document.querySelector('main')), heading:shown(document.querySelector('main h1')),
        menu:shown(document.querySelector('.aien-nav-more-button')),
        engineer:!!document.querySelector('a[href="/engineer/"]')}; })()`);
    if (state.path !== '/' || state.door || !state.main || !state.heading || !state.menu || !state.engineer)
      fail('restored homepage scripts='+scripts, JSON.stringify(state));
    await p.click('.aien-nav-more-button');
    const menu = await p.evaluate(`(() => { const a=document.querySelector('.aien-nav-panel a[href="/engineer/"]'); const r=a.getBoundingClientRect(); return a.checkVisibility() && r.left>=0 && r.right<=innerWidth; })()`);
    if (!menu) fail('restored homepage', 'mobile menu does not expose Meet the Engineer within the viewport');
    await p.close();
  });
}

async function engineerPass(cdp) {
  report.engineer = [];
  for (const width of [320,390,768]) await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, {width,height:844});
    await p.go('/engineer/'); await p.key('Escape');
    const state = await p.evaluate(`(() => {
      const sc=document.querySelector('.uni-scroll');
      const links=[...document.querySelectorAll('.planet')];
      return {overflow:sc.scrollWidth>sc.clientWidth+1,
        outside:links.filter(e=>{const r=e.getBoundingClientRect();return r.left<0 || r.right>innerWidth;}).map(e=>e.textContent.trim()),
        small:links.filter(e=>e.getBoundingClientRect().height<44).map(e=>e.textContent.trim()),
        topics:links.map(e=>e.getAttribute('href'))}; })()`);
    report.engineer.push({width,...state});
    if (state.overflow || state.outside.length || state.small.length) fail('engineer '+width, JSON.stringify(state));
    for (const href of state.topics) {
      await p.click('.planet[href="'+href+'"]');
      const shown = await p.evaluate(`(() => {const e=document.querySelector(${JSON.stringify(href)}); const r=e.getBoundingClientRect();return e.checkVisibility() && r.left>=0 && r.right<=innerWidth;})()`);
      if (!shown) fail('engineer '+width, href+' panel is not readable within the screen');
      await p.click(href+' .world-close');
    }
    await p.close();
  });
  // The life map is a full-bleed galaxy on the near-black Turing ground
  // (Drake, 2026-11-06); a boxed main or the navy palette is a regression.
  for (const width of [1365,390]) await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, {width,height:900});
    await p.go('/engineer/'); await p.key('Escape');
    const look = await p.evaluate(`(() => { const m=document.querySelector('main').getBoundingClientRect();
      return {main:Math.round(m.width), page:document.documentElement.clientWidth, ground:getComputedStyle(document.body).backgroundColor}; })()`);
    report.engineer.push({width,...look});
    if (look.main !== look.page || look.ground !== 'rgb(8, 9, 12)') fail('engineer galaxy '+width, JSON.stringify(look));
    await p.close();
  });
}

async function restoredInteractions(cdp) {
  await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, {width:1365,height:1000});
    await p.s('Page.addScriptToEvaluateOnNewDocument', {source:"localStorage.setItem('aien-allen-intro-seen','1')"});
    // The Turing game and terminal moved, unchanged, from / to /record/ (Drake, 2026-11-09);
    // the homepage opens directly on the product.
    await p.go('/record/');
    const state = await p.evaluate("({round:document.getElementById('tg-round').textContent,closed:!!document.getElementById('tg-zero').closest('details:not([open])')})");
    if (state.closed) throw new Error('The restored Turing game is hidden inside a closed panel');
    await p.click('#tg-zero');
    const round = await p.evaluate("document.getElementById('tg-round').textContent");
    if (round === state.round) throw new Error('Turing game did not advance after a click');
    await p.click('[data-cmd="sys_telemetry"]');
    const output = await p.evaluate("document.getElementById('terminal-output').textContent");
    if (!output.includes('sys_telemetry')) throw new Error('Terminal did not answer its telemetry button');
    await p.close();
  });
}

async function perfPass(cdp) {
  for (const path of PERF_PAGES) await withContext(cdp, async ctx => {
    const p = await page(cdp, ctx, { width: 390, height: 844, throttle: PERF });
    await p.go(path, 4000);
    const m = await p.evaluate(`({ lcp: window.__chk.lcp, lcpEl: window.__chk.lcpEl, cls: window.__chk.cls })`);
    const row = { path, lcp_ms: Math.round(m.lcp), lcp_element: m.lcpEl, cls: Number(m.cls.toFixed(4)), bytes: p.st.bytes };
    report.perf.push(row);
    if ((path === '/' || path === '/benchmark/') && row.bytes >= 100000) fail('product transfer '+path, String(row.bytes));
    if (!(m.lcp > 0)) fail(`perf ${path}`, 'no LCP entry');
    if (m.lcp > PERF.lcp) fail(`perf ${path}`, `LCP ${row.lcp_ms} ms > ${PERF.lcp} ms (${m.lcpEl})`);
    if (m.cls > PERF.cls) fail(`perf ${path}`, `CLS ${row.cls} > ${PERF.cls}`);
    await p.close();
  });
}

const chrome = await launch();
let cdp;
try {
  cdp = new Cdp(chrome.ws); await cdp.open();
  report.browser = (await cdp.send('Browser.getVersion')).product;
  await pagePass(cdp);
  await networkPass(cdp);
  await productPass(cdp);
  await restoredHomePass(cdp);
  await engineerPass(cdp);
  await doorPass(cdp);
  await consentPass(cdp);
  await restoredInteractions(cdp);
  await perfPass(cdp);
} catch (e) {
  fail('harness', e.stack || String(e));
} finally {
  try { cdp?.ws.close(); } catch (_) {}
  chrome.proc.kill('SIGTERM');
  await pause(500);
  rmSync(chrome.dir, { recursive: true, force: true });
}
report.failures = failures;
if (args.report) writeFileSync(args.report, JSON.stringify(report, null, 1) + '\n');
for (const r of report.perf) console.log(`perf ${r.path} lcp=${r.lcp_ms}ms cls=${r.cls} bytes=${r.bytes}`);
for (const f of failures) console.log(`FAIL ${f}`);
console.log(`SITE-BROWSER ${failures.length ? 'FAIL' : 'PASS'} ${report.browser} pages=${report.pages.length} perf=${report.perf.length} failures=${failures.length}`);
process.exit(failures.length ? 1 : 0);
