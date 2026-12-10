// Universe map: planets are plain links to #w-<id>; this only adds keyboard
// travel, Escape to close, focus handling, and same-origin live telemetry sync
// from /engineer/live.json. Everything works without JS using SSR fallbacks.
(function () {
  var uni = document.querySelector('.uni');
  if (uni) {
    var worlds = Array.prototype.slice.call(uni.querySelectorAll('.world'));
    function current() {
      var id = location.hash.slice(1);
      return worlds.filter(function (w) { return w.id === id; })[0] || null;
    }
    function syncState() {
      var w = current();
      uni.classList.toggle('has-world', !!w);
      uni.querySelectorAll('.planet').forEach(function (p) {
        p.classList.toggle('is-active', !!w && p.getAttribute('href') === '#' + w.id);
      });
      if (w) { var h = w.querySelector('h2'); if (h) { h.setAttribute('tabindex', '-1'); h.focus({ preventScroll: true }); } }
    }
    window.addEventListener('hashchange', syncState);
    syncState();
    document.addEventListener('keydown', function (e) {
      var w = current();
      if (e.key === 'Escape' && w) { history.pushState(null, '', location.pathname + '#map'); syncState(); return; }
      if (!w || e.target.closest('input,textarea')) return;
      var sel = e.key === 'ArrowRight' ? '.world-next' : e.key === 'ArrowLeft' ? '.world-prev' : null;
      var a = sel && w.querySelector(sel);
      if (a) { e.preventDefault(); location.hash = a.getAttribute('href'); }
    });
  }

  // Same-origin live telemetry refresh (/engineer/live.json, zero third-party calls).
  var liveNodes = document.querySelectorAll('[data-live]');
  if (!liveNodes.length || typeof fetch !== 'function') return;

  function applyLive(data) {
    if (!data || typeof data !== 'object') return;
    for (var i = 0; i < liveNodes.length; i++) {
      var el = liveNodes[i];
      var key = el.getAttribute('data-live');
      if (key && Object.prototype.hasOwnProperty.call(data, key) && data[key] != null) {
        el.textContent = String(data[key]);
      }
    }
  }

  function refreshLive() {
    fetch('/engineer/live.json', { cache: 'no-store', credentials: 'omit' })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(applyLive)
      .catch(function () {});
  }

  refreshLive();
  setInterval(refreshLive, 30000);
})();
