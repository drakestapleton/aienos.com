/* Saying hello to Aien consents to X pixel rfrlz. No external load before yes. */
(function () {
  'use strict';
  // Drake supplies the real X event IDs. Empty means disabled, never a fake event.
  const eventIds = Object.freeze({ pageVisit: '', introducedToAllen: '' });
  var conversionIds = {};
  var key = 'aien-allen-intro-consent';
  var seenKey = 'aien-allen-intro-seen';
  var clickKey = 'aien-allen-intro-twclid';
  var landingClick = new URLSearchParams(window.location.search).get('twclid');
  var dialog = document.getElementById('aien-allen-intro');
  if (!dialog || dialog.dataset.ready) return;
  dialog.dataset.ready = 'true';
  var choice = null;
  var loaded = false;
  var previousFocus = null;
  var status = document.getElementById('allen-intro-status');
  // Global Privacy Control: the popup never offers the pixel on its own.
  var gpc = window.navigator.globalPrivacyControl === true;
  try { choice = localStorage.getItem(key); } catch (_) { /* No stored consent. */ }
  // Session refusal also wins if local storage became read-only after a Yes.
  try { if (sessionStorage.getItem(key) === 'no') choice = 'no'; } catch (_) {}
  if (window.location.hash === '#allen-intro-no') choice = 'no';

  // The popup opens by itself once per browser; without local storage, once per tab session.
  function seen() {
    var mark = null;
    try { mark = localStorage.getItem(seenKey); } catch (_) {}
    if (!mark) try { mark = sessionStorage.getItem(seenKey); } catch (_) {}
    return !!mark;
  }
  function markSeen() {
    try { localStorage.setItem(seenKey, '1'); return; } catch (_) {}
    try { sessionStorage.setItem(seenKey, '1'); } catch (_) {}
  }

  // The chat page at /aien/ renders #allen with data-mode="anonymous" until its own memory consent.
  function anonymousChat() {
    var chat = document.getElementById('allen');
    return !!chat && chat.dataset.mode !== 'remembered';
  }

  function sendEvent(kind) {
    var id = eventIds[kind];
    if (choice !== 'yes' || !loaded || !id || conversionIds[kind]) return;
    // Keep this exact ID when a future backend sends the matching server event.
    var conversionId = window.crypto.randomUUID();
    conversionIds[kind] = conversionId;
    twq('event', id, { conversion_id: conversionId });
  }

  function loadPixel() {
    // An anonymous chat stays anonymous: the pixel never loads beside it.
    if (choice !== 'yes' || loaded || anonymousChat()) return;
    // Retain attribution only in a consenting visitor's browser, not on a server.
    if (landingClick) {
      try { localStorage.setItem(clickKey, landingClick); } catch (_) {}
    }
    loaded = true;
    // Official X base code, unchanged, executed only after explicit consent.
    !function(e,t,n,s,u,a){e.twq||(s=e.twq=function(){s.exe?s.exe.apply(s,arguments):s.queue.push(arguments);
    },s.version='1.1',s.queue=[],u=t.createElement(n),u.async=!0,u.src='https://static.ads-twitter.com/uwt.js',
    a=t.getElementsByTagName(n)[0],a.parentNode.insertBefore(u,a))}(window,document,'script');
    twq('config','rfrlz');
    sendEvent('pageVisit');
  }

  function describe(saved) {
    if (status) status.textContent = (choice === 'yes'
      ? 'You said hello to Aien. X tracking is allowed in this browser.'
      : 'You have not agreed to say hello to Aien. X tracking is off.')
      + (saved === false ? ' Your browser could not save this choice; it applies to this page only.' : '');
  }

  function close() {
    if (dialog.open) dialog.close();
    if (previousFocus && previousFocus.isConnected) previousFocus.focus();
  }

  function choose(value) {
    choice = value;
    var saved = true;
    try { localStorage.setItem(key, value); } catch (_) { saved = false; }
    if (value === 'no') {
      try { localStorage.removeItem(clickKey); } catch (_) {}
    }
    try {
      if (value === 'no') sessionStorage.setItem(key, 'no');
      else sessionStorage.removeItem(key);
    } catch (_) {}
    if (value === 'yes' && window.location.hash === '#allen-intro-no') {
      history.replaceState(null, '', window.location.pathname + window.location.search);
    }
    close();
    describe(saved);
    if (value === 'yes') {
      loadPixel();
      sendEvent('introducedToAllen');
    }
    // A loaded third-party script cannot be recalled. A fresh document stops it.
    else if (loaded) {
      // Preserve refusal through reload even if all browser storage is unavailable.
      if (!saved) window.location.hash = 'allen-intro-no';
      window.location.reload();
    }
  }

  function open() {
    if (dialog.open) return;
    previousFocus = document.activeElement;
    dialog.showModal();
    document.getElementById('allen-intro-no').focus();
  }

  // "Who can see me right now?": read only from this document and browser, shown
  // only in the panel, never sent or stored. Resource timing lists every origin this page loaded.
  var who = document.getElementById('allen-intro-who');
  var trackers = document.getElementById('allen-intro-trackers');
  var watching = false;
  var outside = [];
  function countOutside() {
    document.getElementById('allen-intro-tracker-count').textContent = String(outside.length);
    document.getElementById('allen-intro-trackers-none').hidden = outside.length > 0;
  }
  function noteResource(entry) {
    var url;
    try { url = new URL(entry.name, window.location.href); } catch (_) { return; }
    if (!/^https?:$/.test(url.protocol) || url.origin === window.location.origin) return;
    if (outside.indexOf(url.origin) !== -1) return;
    outside.push(url.origin);
    // Only an X origin loaded after a yes in this document is named as the pixel.
    var pixel = choice === 'yes' && loaded && /(^|\.)(ads-twitter\.com|twitter\.com|x\.com|t\.co)$/.test(url.hostname);
    var item = document.createElement('li');
    item.textContent = url.host + (pixel ? ': my X pixel, loaded because you said hello' : '');
    trackers.appendChild(item);
    countOutside();
  }
  function browserFacts() {
    var nav = window.navigator;
    var screen = window.screen;
    var list = document.getElementById('allen-intro-facts');
    [
      ['Browser', nav.userAgent || 'not shared'],
      ['Platform', (nav.userAgentData && nav.userAgentData.platform) || nav.platform || 'not shared'],
      ['Language', (nav.languages && nav.languages.length ? nav.languages.join(', ') : nav.language) || 'not shared'],
      ['Time zone', Intl.DateTimeFormat().resolvedOptions().timeZone || 'not shared'],
      ['Screen size', screen ? screen.width + ' x ' + screen.height : 'not shared'],
      ['Came from', document.referrer || 'no referrer sent'],
      ['Do Not Track', nav.doNotTrack === '1' ? 'on' : 'off'],
      ['Global Privacy Control', gpc ? 'on' : 'off'],
      ['Cookies enabled', nav.cookieEnabled ? 'yes' : 'no'],
    ].forEach(function (row) {
      var term = document.createElement('dt');
      var value = document.createElement('dd');
      term.textContent = row[0];
      value.textContent = row[1];
      list.appendChild(term);
      list.appendChild(value);
    });
  }
  function watch() {
    if (watching) return;
    watching = true;
    browserFacts();
    countOutside();
    if (window.performance && window.performance.getEntriesByType) window.performance.getEntriesByType('resource').forEach(noteResource);
    // Later loads too, such as the X pixel after a yes.
    if (window.PerformanceObserver) new window.PerformanceObserver(function (list) { list.getEntries().forEach(noteResource); })
      .observe({ type: 'resource', buffered: true });
  }
  who.addEventListener('toggle', function () { if (who.open) watch(); });

  document.getElementById('allen-intro-no').addEventListener('click', function () { choose('no'); });
  document.getElementById('allen-intro-yes').addEventListener('click', function () { choose('yes'); });
  dialog.addEventListener('cancel', function (event) { event.preventDefault(); choose('no'); });
  document.querySelectorAll('[data-allen-intro-open]').forEach(function (button) {
    button.hidden = false;
    button.addEventListener('click', open);
  });
  document.querySelectorAll('[data-allen-intro-stop]').forEach(function (button) {
    button.hidden = false;
    button.addEventListener('click', function () { choose('no'); });
  });
  // A No in another tab also stops this document if the pixel was already loaded.
  window.addEventListener('storage', function (event) {
    if (event.storageArea !== localStorage || (event.key !== key && event.key !== null)) return;
    choice = event.newValue;
    if (choice !== 'yes') {
      try { localStorage.removeItem(clickKey); } catch (_) {}
    }
    close();
    describe();
    if (choice !== 'yes' && loaded) window.location.reload();
  });
  describe();
  if (choice === 'yes') loadPixel();
  // Asked once: recorded on first display, answered or not, and unanswered means no pixel.
  // Never by itself under GPC, on /privacy/ or on the chat page; Review my choice still opens it.
  else if (choice !== 'no' && !gpc && !seen() && !document.getElementById('allen-intro-privacy') && !document.getElementById('allen')) {
    markSeen();
    open();
  }
}());
