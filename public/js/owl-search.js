(function(){
  var root = document.getElementById('owl-library') || document.querySelector('.owl-shell');
  var input = document.getElementById('owl-q');
  var form = document.getElementById('owl-search-form');
  var clearBtn = document.getElementById('owl-clear');
  var statusEl = document.getElementById('owl-status');
  var emptyEl = document.getElementById('owl-empty');
  if (!root || !input) return;
  var chambers = Array.prototype.slice.call(root.querySelectorAll('.owl-chamber'));
  var pills = Array.prototype.slice.call(root.querySelectorAll('.owl-pill'));
  var cards = [];
  var cardById = {};
  chambers.forEach(function(ch){
    var chTopic = ch.getAttribute('data-topic') || '';
    Array.prototype.slice.call(ch.querySelectorAll('.owl-card')).forEach(function(card){
      var t = card.getAttribute('data-topic') || chTopic;
      cards.push({ el: card, ch: ch, topic: t, text: (card.textContent || '').toLowerCase() });
      if (card.id) cardById[card.id] = card;
    });
  });
  var total = cards.length;
  var activeTopic = 'full';

  function syncPills(){
    pills.forEach(function(p){
      p.setAttribute('aria-pressed', (p.getAttribute('data-topic') || 'full') === activeTopic ? 'true' : 'false');
    });
  }

  function apply(){
    var raw = (input.value || '').trim();
    var tokens = raw ? raw.toLowerCase().split(/\s+/).filter(Boolean) : [];
    var shown = 0;
    var chShown = {};
    for (var i = 0; i < cards.length; i++){
      var item = cards[i];
      var ok = (activeTopic === 'full' || item.topic === activeTopic);
      if (ok && tokens.length){
        for (var j = 0; j < tokens.length; j++){
          if (item.text.indexOf(tokens[j]) === -1){ ok = false; break; }
        }
      }
      item.el.hidden = !ok;
      if (ok){
        shown++;
        var ct = item.ch.getAttribute('data-topic') || item.topic;
        chShown[ct] = (chShown[ct] || 0) + 1;
      }
    }
    for (var c = 0; c < chambers.length; c++){
      var ct2 = chambers[c].getAttribute('data-topic') || '';
      chambers[c].hidden = !(chShown[ct2] > 0);
    }
    if (clearBtn) clearBtn.hidden = (!raw && activeTopic === 'full');
    if (emptyEl) emptyEl.hidden = (shown > 0);
    if (statusEl){
      statusEl.textContent = (shown === total && !raw && activeTopic === 'full')
        ? ('Showing ' + total + ' of ' + total + ' papers')
        : ('Matched ' + shown + ' of ' + total + ' papers' + (raw ? (' for "' + raw + '"') : ''));
    }
    try {
      var u = new URL(window.location.href);
      if (raw) u.searchParams.set('q', raw); else u.searchParams.delete('q');
      if (activeTopic !== 'full') u.searchParams.set('topic', activeTopic.replace(/^topic-/, ''));
      else u.searchParams.delete('topic');
      window.history.replaceState(null, '', u.pathname + u.search + u.hash);
    } catch (_) {}
  }

  function revealCardByHash(hash){
    if (!hash || hash.indexOf('#paper-') !== 0) return false;
    var id = hash.slice(1);
    var card = cardById[id] || document.getElementById(id);
    if (!card) return false;
    if (card.hidden || activeTopic !== 'full' || (input.value || '').trim()){
      input.value = '';
      activeTopic = 'full';
      syncPills();
      apply();
      card.hidden = false;
    }
    var reduce = false;
    try { reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches; } catch (_) {}
    card.scrollIntoView({ behavior: reduce ? 'auto' : 'smooth', block: 'center' });
    card.classList.remove('owl-card-highlight');
    void card.offsetWidth;
    card.classList.add('owl-card-highlight');
    setTimeout(function(){ card.classList.remove('owl-card-highlight'); }, 2300);
    return true;
  }

  function revealTopicByHash(hash){
    if (!hash || hash.indexOf('#topic-') !== 0) return false;
    var id = hash.slice(1);
    var sec = document.getElementById(id);
    if (!sec) return false;
    input.value = '';
    activeTopic = pills.some(function(b){ return b.getAttribute('data-topic') === id; }) ? id : 'full';
    syncPills();
    apply();
    sec.hidden = false;
    var reduce = false;
    try { reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches; } catch (_) {}
    sec.scrollIntoView({ behavior: reduce ? 'auto' : 'smooth', block: 'start' });
    return true;
  }

  root.addEventListener('click', function(e){
    var a = e.target && e.target.closest ? e.target.closest('a[href^="#paper-"], a[href^="#topic-"]') : null;
    if (!a) return;
    var href = a.getAttribute('href') || '';
    var handled = (href.indexOf('#paper-') === 0) ? revealCardByHash(href) : revealTopicByHash(href);
    if (handled){
      e.preventDefault();
      try {
        var u = new URL(window.location.href);
        u.hash = href;
        window.history.replaceState(null, '', u.pathname + u.search + u.hash);
      } catch (_) {}
    }
  });

  pills.forEach(function(btn){
    btn.addEventListener('click', function(){
      activeTopic = btn.getAttribute('data-topic') || 'full';
      syncPills();
      apply();
    });
  });

  input.addEventListener('input', apply);
  input.addEventListener('keydown', function(e){
    if (e.key === 'Enter'){
      e.preventDefault();
      if (e.isComposing || e.keyCode === 229) return;
      apply();
    } else if (e.key === 'Escape' && (input.value || activeTopic !== 'full')){
      input.value = '';
      activeTopic = 'full';
      syncPills();
      apply();
    }
  });
  if (form) form.addEventListener('submit', function(e){ e.preventDefault(); apply(); });
  if (clearBtn) clearBtn.addEventListener('click', function(){
    input.value = '';
    activeTopic = 'full';
    syncPills();
    apply();
    input.focus();
  });
  document.addEventListener('keydown', function(e){
    if (e.key === '/' && document.activeElement !== input && !e.ctrlKey && !e.metaKey && !e.altKey){
      var tag = document.activeElement ? document.activeElement.tagName : '';
      if (tag !== 'INPUT' && tag !== 'TEXTAREA' && tag !== 'SELECT'){
        e.preventDefault();
        input.focus();
      }
    }
  });
  try {
    var p = new URLSearchParams(window.location.search);
    var q0 = p.get('q');
    var t0 = p.get('topic');
    if (q0) input.value = q0;
    if (t0){
      var cand = (t0.indexOf('topic-') === 0) ? t0 : ('topic-' + t0);
      if (pills.some(function(b){ return b.getAttribute('data-topic') === cand; })){
        activeTopic = cand;
      }
    }
  } catch (_) {}
  syncPills();
  apply();
  if (window.location.hash && window.location.hash.indexOf('#paper-') === 0){
    setTimeout(function(){ revealCardByHash(window.location.hash); }, 30);
  }
})();

(function(){
  var root = document.getElementById('owl-library') || document.querySelector('.owl-shell');
  if (!root) return;

  /* 1. Plain-English / Scientist View Toggle (Plain-English default, ?view=scientist deep-link) */
  var viewBtns = Array.prototype.slice.call(root.querySelectorAll('.owl-view-btn'));
  var viewNote = document.getElementById('owl-view-status');
  var techDetails = Array.prototype.slice.call(root.querySelectorAll('details.owl-tech'));
  function setView(mode, pushUrl){
    var m = (mode === 'scientist') ? 'scientist' : 'plain';
    root.setAttribute('data-owl-view', m);
    viewBtns.forEach(function(b){
      b.setAttribute('aria-pressed', b.getAttribute('data-view') === m ? 'true' : 'false');
    });
    var openState = (m === 'scientist');
    for (var i = 0; i < techDetails.length; i++){
      techDetails[i].open = openState;
    }
    if (viewNote){
      viewNote.textContent = (m === 'plain')
        ? 'Plain-English View active: showing concise non-specialist summaries with expandable technical details.'
        : 'Scientist View active: showing full Lean 4 counts, omh08 Goldilocks digests, and technical abstracts.';
    }
    if (pushUrl){
      try {
        var u = new URL(window.location.href);
        if (m === 'scientist') u.searchParams.set('view', 'scientist');
        else u.searchParams.delete('view');
        window.history.replaceState(null, '', u.pathname + u.search + u.hash);
      } catch (_) {}
    }
  }
  viewBtns.forEach(function(btn){
    btn.addEventListener('click', function(){
      setView(btn.getAttribute('data-view'), true);
    });
  });
  var initView = 'plain';
  try {
    var sp = new URLSearchParams(window.location.search);
    if (sp.get('view') === 'scientist' || window.location.hash.indexOf('view=scientist') !== -1) initView = 'scientist';
  } catch (_) {}
  setView(initView, false);

  /* 2. Interactive Explorer Tabs */
  var tabs = Array.prototype.slice.call(root.querySelectorAll('.owl-lab-tab'));
  var panels = Array.prototype.slice.call(root.querySelectorAll('.owl-lab-panel'));
  tabs.forEach(function(tab){
    tab.addEventListener('click', function(){
      var target = tab.getAttribute('aria-controls');
      tabs.forEach(function(t){ t.setAttribute('aria-selected', t === tab ? 'true' : 'false'); });
      panels.forEach(function(p){ p.hidden = (p.id !== target); });
    });
  });

  /* 3. Zero-Install 672-Byte OMSC01 Binary Capsule Verifier (Exact GF(2^64 - 2^32 + 1) BigInt) */
  var capOut = document.getElementById('owl-cap-out');
  var capFile = document.getElementById('owl-cap-file');
  var capPresets = {
    paper01: {
      name: 'Paper 01: OMSC01 Inaugural Capsule (inaugural.omp)',
      b64: 'T01TQzAxAQAfAAAA/wMAADC7yNdxHV09yd2LHPXuhPAAAAAAAAAAAAAAMTBDU01PAQAAAAAAAAABAAAAAAAFANUIo4WIakQk0EXUWRJqp84BAAAAAAAAAMYmBwgTIxUwAQAAAAAAAADGJgcIEyMVMAIAAAAAAAAAAwAAAAYABQCrEUYLF9WDSN/a5eDNBFVLAQAAAAAAAABV0bgENNU6AQIAAAAAAAAAVdG4BDTVOgEDAAAAAAAAAAcAAAAKAAUAgxrpkKM/w2xzy0LmsHP6bgEAAAAAAAAAgUgKe0TCq0sDAAAAAAAAAIFICntEwqtLBAAAAAAAAAAPAAAACgAFAF8jjBYsqgKR9FhLc+4t9LABAAAAAAAAAJRi9mbrMML3BAAAAAAAAACUYvZm6zDC9wUAAAAAAAAAHwAAAAoABQBDLC+ctBRCtdi6BxCOKczTAQAAAAAAAADZcpk806SoKAUAAAAAAAAA2XKZPNOkqCgGAAAAAAAAAD8AAAAKAAUANzXSIT1/gdnqJFMKdYCrbwEAAAAAAAAAb7pBq91vkoMGAAAAAAAAAG+6Qavdb5KDBwAAAAAAAAB/AAYACgAFAEs+e6fF6cD9/hPFoMG4emUBAAAAAAAAALwKfIGzq68zBwAAAAAAAAC8CnyBs6uvMwgAAAAAAAAA/wAGAAoABQCeRx4tT1QAIoRPZjGy9e+7AQAAAAAAAAAmfefHRuiN2ggAAAAAAAAAJn3nx0bojdoJAAAAAAAAAP8BBgAKAAUAclHBste+P0bAL3ZM5mt1gwEAAAAKAAAAwo9Z4kdE3foJAAAAAAAAAMKPWeJHRN36CgAAAAAAAAD/AwYACgAFAEZcZDhgKX9qrdY8ZRVqCHIBAAAACgAAAMndixz17oTw'
    },
    holon137: {
      name: 'Paper 138: Holon STABFID-6B Capsule (holon_stabfid6b.omp)',
      b64: 'T01TQzAxAQAfAAAA/wMAAPa4+2pcKr/cE1oyjxEGqYoAAAAAAAAAAAAAMTBDU01PAQAAAAAAAAAAAAAAAAAAAHCPAAAAAAAA4BAAAAAAAAAAAAAAAAAAAK0CU4PdwAOeAQAAAAAAAACtAlOD3cADngIAAAAAAAAAAAAAAAAAAABUXAAAAAAAAPcIAAAAAAAAAAAAAAAAAACPg/HcqOvdSQIAAAAAAAAAj4Px3Kjr3UkDAAAAAAAAAAAAAAAAAAAAQCJiAAAAAABA3ocAAAAAAAAAAAAAAAAAyTls/7cDissDAAAAAAAAAMk5bP+3A4rLBAAAAAAAAAAAAAAAAAAAAOipHVQAAAAAcMXq/wAAAAAAAAAAAAAAAD7gtz/eIPDTBAAAAAAAAAA+4Lc/3iDw0wUAAAAAAAAAAAAAAAAAAADkSTBXAAAAAKAr7f8AAAAAAAAAAAAAAAAo9GOY2nj58QUAAAAAAAAAKPRjmNp4+fEGAAAAAAAAAAAAAAAAAAAAzhEPAAAAAAAAAAgAAAAAAAAAAAAAAAAAFSjaCE9MEgkGAAAAAAAAABUo2ghPTBIJBwAAAAAAAAAAAAUAAAAFAAUAAAAAAAAABQAAAAAAAAAAAAAAAAAAAPZCndE7C841BwAAAAAAAAD2Qp3ROwvONQgAAAAAAAAAAAAAAAAAAACYCAAAAAAAALWcAAAAAAAAAAAAAAAAAADTw87Ne4tTowgAAAAAAAAA08POzXuLU6MJAAAAAAAAAAAAAAAAAAAAEwAAAAAAAAAAAAAAAAAAAAEAAAATAAAAcUx3P5Ht0tsJAAAAAAAAAHFMdz+R7dLbCgAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAcI8AAAAAAAAAAAAAAAAAABNaMo8RBqmK'
    }
  };
  var activeCapBytes = null;
  var activeCapName = '';

  function b64ToBytes(str){
    var bin = window.atob(str);
    var out = new Uint8Array(bin.length);
    for (var i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }
  function u64le(bytes, off){
    var v = 0n;
    for (var i = 0; i < 8; i++){
      v |= BigInt(bytes[off + i]) << BigInt(i * 8);
    }
    return v;
  }
  function hex64(v){
    var s = v.toString(16);
    while (s.length < 16) s = '0' + s;
    return '0x' + s;
  }
  function clearNode(el){
    while (el.firstChild) el.removeChild(el.firstChild);
  }
  function addLine(parent, text, cls){
    var d = document.createElement('div');
    if (cls) d.className = cls;
    d.textContent = text;
    parent.appendChild(d);
    return d;
  }

  function verifyOmsc01(bytes, label){
    if (!capOut) return;
    clearNode(capOut);
    var GF_P = 0xffffffff00000001n;
    var GENESIS = 0x4f4d534330310000n;
    var P1 = 0x243f6a8885a308d3n;
    var ok = true;
    var reason = '';
    if (!bytes || bytes.length !== 672){
      ok = false;
      reason = 'Expected exact 672 bytes, got ' + (bytes ? bytes.length : 0) + ' bytes (ERR_TAMPER rc=61).';
    }
    var magic = '';
    if (ok){
      for (var m = 0; m < 6; m++) magic += String.fromCharCode(bytes[m]);
      if (magic !== 'OMSC01'){
        ok = false;
        reason = 'Bad magic header "' + magic + '" (expected OMSC01, rc=61).';
      }
    }
    var stages = [];
    var x0 = 1n;
    var prev = GENESIS;
    var hdrX0 = 0n;
    var hdrRoot = 0n;
    if (ok){
      hdrX0 = u64le(bytes, 16);
      hdrRoot = u64le(bytes, 24);
      for (var s = 0; s < 10; s++){
        var off = 32 + s * 64;
        var stPrev = u64le(bytes, off + 8);
        var w32 = u64le(bytes, off + 32);
        var w40 = u64le(bytes, off + 40);
        var stOut = u64le(bytes, off + 56);
        var linkOk = (stPrev === prev);
        if (!linkOk && ok){
          ok = false;
          reason = 'Stage S' + s + ' hash-chain break: prev=' + hex64(stPrev) + ' expected ' + hex64(prev) + ' (ERR_TAMPER rc=61).';
        }
        x0 = ((x0 * P1) + (w32 + w40)) % GF_P;
        prev = stOut;
        stages.push({ idx: s, ok: linkOk, out: stOut });
      }
      if (ok && x0 !== hdrX0){
        ok = false;
        reason = 'Goldilocks omh08 digest mismatch: computed ' + hex64(x0) + ' against header ' + hex64(hdrX0) + ' (ERR_TAMPER rc=61).';
      }
      if (ok && prev !== hdrRoot){
        ok = false;
        reason = 'Final root mismatch: stage9 ' + hex64(prev) + ' against header ' + hex64(hdrRoot) + ' (ERR_TAMPER rc=61).';
      }
    }
    var badge = document.createElement('span');
    badge.className = 'owl-verdict ' + (ok ? 'owl-verdict-pass' : 'owl-verdict-fail');
    badge.textContent = ok ? 'VERIFIED PASS (rc=0, 672 B OMSC01)' : 'REJECTED FAIL-CLOSED (ERR_TAMPER rc=61)';
    capOut.appendChild(badge);
    addLine(capOut, 'Capsule: ' + label);
    if (bytes && bytes.length === 672){
      addLine(capOut, 'Magic: ' + magic + ' | Computed omh08: ' + hex64(x0) + ' | Header omh08: ' + hex64(hdrX0));
      addLine(capOut, 'Final Root: ' + hex64(prev) + ' | Header Root: ' + hex64(hdrRoot));
    }
    if (!ok){
      addLine(capOut, 'Failure Detail: ' + reason);
    } else {
      addLine(capOut, 'Result: 10/10 stage hash links intact and GF(2^64 - 2^32 + 1) polynomial digest matches bit-for-bit.');
    }
    if (stages.length === 10){
      var grid = document.createElement('div');
      grid.className = 'owl-stage-grid';
      stages.forEach(function(st){
        var cell = document.createElement('div');
        cell.className = 'owl-stage-cell ' + (st.ok && ok ? 'owl-stage-ok' : (st.ok ? '' : 'owl-stage-bad'));
        cell.textContent = 'S' + st.idx + ': ' + (st.ok ? 'OK ' : 'BAD ') + hex64(st.out).slice(0, 10);
        grid.appendChild(cell);
      });
      capOut.appendChild(grid);
    }
  }

  function loadPreset(key){
    var p = capPresets[key];
    if (!p) return;
    activeCapBytes = b64ToBytes(p.b64);
    activeCapName = p.name;
    verifyOmsc01(activeCapBytes, activeCapName);
  }
  var capBtns = Array.prototype.slice.call(root.querySelectorAll('[data-cap-preset]'));
  capBtns.forEach(function(btn){
    btn.addEventListener('click', function(){
      var k = btn.getAttribute('data-cap-preset');
      if (k === 'tamper'){
        if (!activeCapBytes) loadPreset('paper01');
        var mut = new Uint8Array(activeCapBytes);
        mut[64] = mut[64] ^ 1;
        verifyOmsc01(mut, activeCapName + ' [1-bit flip at byte 64, Stage 0 witness]');
      } else {
        loadPreset(k);
      }
    });
  });
  if (capFile){
    capFile.addEventListener('change', function(){
      var f = capFile.files && capFile.files[0];
      if (!f) return;
      var r = new FileReader();
      r.onload = function(){
        activeCapBytes = new Uint8Array(r.result);
        activeCapName = f.name + ' (' + activeCapBytes.length + ' B)';
        verifyOmsc01(activeCapBytes, activeCapName);
      };
      r.readAsArrayBuffer(f);
    });
  }
  if (capOut) loadPreset('paper01');

  /* 4. Interactive 4-Qubit Stabilizer & Fixed-Frame against Clock-Free Lightcone Explorer */
  var simOut = document.getElementById('owl-sim-out');
  var simMode = 'ghz4';
  var errX = [0, 0, 0, 0];
  var errZ = [0, 0, 0, 0];
  var skewTicks = 0;

  function sympInner(ax, az, bx, bz){
    var acc = 0;
    for (var i = 0; i < 4; i++) acc ^= ((ax[i] & bz[i]) ^ (az[i] & bx[i]));
    return acc;
  }
  function renderSim(){
    if (!simOut) return;
    clearNode(simOut);
    if (simMode === 'ghz4' || simMode === 'broken_stab'){
      var gens = [
        { name: 'g0 = Z0 Z1', x: [0,0,0,0], z: [1,1,0,0] },
        { name: 'g1 = Z1 Z2', x: [0,0,0,0], z: [0,1,1,0] },
        { name: 'g2 = Z2 Z3', x: [0,0,0,0], z: [0,0,1,1] },
        { name: 'g3 = X0 X1 X2 X3', x: [1,1,1,1], z: [0,0,0,0] }
      ];
      if (simMode === 'broken_stab'){
        gens[3] = { name: 'g3* = X0 (Injected Anti-Commuting Fault)', x: [1,0,0,0], z: [0,0,0,0] };
      }
      var antiPairs = 0;
      for (var i = 0; i < 4; i++){
        for (var j = i + 1; j < 4; j++){
          if (sympInner(gens[i].x, gens[i].z, gens[j].x, gens[j].z) !== 0) antiPairs++;
        }
      }
      var syn = [];
      var synSum = 0;
      for (var k = 0; k < 4; k++){
        var sbit = sympInner(gens[k].x, gens[k].z, errX, errZ);
        syn.push(sbit);
        synSum += sbit;
      }
      var isPass = (antiPairs === 0 && synSum === 0);
      var badge = document.createElement('span');
      badge.className = 'owl-verdict ' + (isPass ? 'owl-verdict-pass' : 'owl-verdict-fail');
      if (antiPairs > 0){
        badge.textContent = 'NEGATIVE CONTROL CAUGHT: ' + antiPairs + ' ANTI-COMMUTING GENERATOR PAIR';
      } else if (synSum > 0){
        badge.textContent = 'SYNDROME TRIGGERED: [' + syn.join(' ') + '] (ERROR DETECTED)';
      } else {
        badge.textContent = 'STABILIZER CODE SPACE INTACT: FIDELITY 1.0000 (0/6 CONFLICTS)';
      }
      simOut.appendChild(badge);
      addLine(simOut, 'Generators: ' + gens.map(function(g){ return g.name; }).join(' | '));
      addLine(simOut, 'Injected Qubit Errors: X=[' + errX.join(',') + ']  Z=[' + errZ.join(',') + ']');
      addLine(simOut, 'GF(2) Symplectic Commutator Conflicts: ' + antiPairs + ' / 6 | Syndrome Vector: [' + syn.join(' ') + ']');
      if (antiPairs > 0){
        addLine(simOut, 'Interpretation: [Z0Z1, X0] != 0 breaks Abelian stabilizer structure; fail-closed gate halts.');
      } else if (synSum > 0){
        addLine(simOut, 'Interpretation: Single-qubit Pauli flip anticommuted with stabilizer parity checks and was caught immediately.');
      } else {
        addLine(simOut, 'Interpretation: Commuting 4-qubit GHZ stabilizers preserve exact code subspace with zero logical leakage.');
      }
    } else {
      var events = [
        { id: 'E0', t: 0, x: 0 },
        { id: 'E1', t: 2, x: 1 },
        { id: 'E2', t: 2, x: -2 },
        { id: 'E3', t: 5, x: 0 }
      ];
      var causalPairs = [];
      var falseAlarms = 0;
      for (var a = 0; a < events.length; a++){
        for (var b = a + 1; b < events.length; b++){
          var dt = events[b].t - events[a].t;
          var dx = Math.abs(events[b].x - events[a].x);
          var causal = (dt >= dx && dt > 0);
          var taSkew = events[a].t + (events[a].x < 0 ? skewTicks : 0);
          var tbSkew = events[b].t + (events[b].x < 0 ? skewTicks : 0);
          if (causal) causalPairs.push(events[a].id + ' -> ' + events[b].id);
          if (!causal && taSkew !== tbSkew && simMode === 'fixed_frame') falseAlarms++;
        }
      }
      var badge2 = document.createElement('span');
      var lcOk = (simMode === 'clock_free' || falseAlarms === 0);
      badge2.className = 'owl-verdict ' + (lcOk ? 'owl-verdict-pass' : 'owl-verdict-fail');
      badge2.textContent = (simMode === 'clock_free')
        ? 'CLOCK-FREE LIGHTCONE INVARIANT: 0 FALSE ALARMS (SKEW=' + skewTicks + ')'
        : (falseAlarms > 0 ? 'FIXED-FRAME SKEW ARTIFACT: ' + falseAlarms + ' FALSE ORDERING ALARM' : 'FIXED-FRAME ZERO SKEW: NO DRIFT APPLIED YET');
      simOut.appendChild(badge2);
      addLine(simOut, 'Causal Poset Edges (dt >= |dx|): ' + causalPairs.join(', '));
      addLine(simOut, 'Spacelike Pair (E1 at x=+1, E2 at x=-2): Local Clock Skew = +' + skewTicks + ' ticks');
      if (simMode === 'fixed_frame'){
        addLine(simOut, 'Fixed-Frame Result: Timestamp comparison reads t(E1)=2 against t_skew(E2)=' + (2 + skewTicks) + ' -> ' + (skewTicks > 0 ? 'FALSE CAUSAL ARROW INFERRED.' : 'click Skew +2 or +5 to expose clock-frame fragility.'));
      } else {
        addLine(simOut, 'Clock-Free Result: Partial-order lightcone checks dt >= |dx| only; spacelike E1 || E2 stays unordered with 0 false races at any skew.');
      }
    }
  }

  var simBtns = Array.prototype.slice.call(root.querySelectorAll('[data-sim-preset]'));
  simBtns.forEach(function(btn){
    btn.addEventListener('click', function(){
      simMode = btn.getAttribute('data-sim-preset');
      errX = [0, 0, 0, 0];
      errZ = [0, 0, 0, 0];
      skewTicks = (simMode === 'fixed_frame') ? 3 : 3;
      simBtns.forEach(function(b){ b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'); });
      renderSim();
    });
  });
  var qBtns = Array.prototype.slice.call(root.querySelectorAll('[data-q-op]'));
  qBtns.forEach(function(btn){
    btn.addEventListener('click', function(){
      var op = btn.getAttribute('data-q-op');
      if (op === 'skew0') skewTicks = 0;
      else if (op === 'skew2') skewTicks = 2;
      else if (op === 'skew5') skewTicks = 5;
      else if (op === 'reset'){ errX = [0,0,0,0]; errZ = [0,0,0,0]; skewTicks = 0; }
      else if (op && op.charAt(0) === 'X'){ var qi = parseInt(op.slice(1), 10); errX[qi] ^= 1; }
      else if (op && op.charAt(0) === 'Z'){ var qj = parseInt(op.slice(1), 10); errZ[qj] ^= 1; }
      renderSim();
    });
  });
  if (simOut) renderSim();
})();
