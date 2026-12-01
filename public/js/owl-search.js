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
  chambers.forEach(function(ch, ci){
    Array.prototype.slice.call(ch.querySelectorAll('.owl-card')).forEach(function(card){
      cards.push({ el: card, ch: ci + 1, text: (card.textContent || '').toLowerCase() });
    });
  });
  var total = cards.length;
  var activeCh = 0;
  function apply(){
    var raw = (input.value || '').trim();
    var tokens = raw ? raw.toLowerCase().split(/\s+/).filter(Boolean) : [];
    var shown = 0;
    var chCounts = [0, 0, 0, 0];
    for (var i = 0; i < cards.length; i++){
      var item = cards[i];
      var ok = (activeCh === 0 || item.ch === activeCh);
      if (ok && tokens.length){
        for (var j = 0; j < tokens.length; j++){
          if (item.text.indexOf(tokens[j]) === -1){ ok = false; break; }
        }
      }
      item.el.hidden = !ok;
      if (ok){ shown++; chCounts[item.ch]++; }
    }
    for (var c = 0; c < chambers.length; c++){
      chambers[c].hidden = (chCounts[c + 1] === 0);
    }
    if (clearBtn) clearBtn.hidden = (!raw && activeCh === 0);
    if (emptyEl) emptyEl.hidden = (shown > 0);
    if (statusEl){
      statusEl.textContent = (shown === total && !raw && activeCh === 0)
        ? ('Showing ' + total + ' of ' + total + ' papers')
        : ('Matched ' + shown + ' of ' + total + ' papers' + (raw ? (' for "' + raw + '"') : ''));
    }
    try {
      var u = new URL(window.location.href);
      if (raw) u.searchParams.set('q', raw); else u.searchParams.delete('q');
      if (activeCh > 0) u.searchParams.set('chamber', String(activeCh)); else u.searchParams.delete('chamber');
      window.history.replaceState(null, '', u.pathname + u.search + u.hash);
    } catch (_) {}
  }
  pills.forEach(function(btn){
    btn.addEventListener('click', function(){
      activeCh = parseInt(btn.getAttribute('data-chamber') || '0', 10) || 0;
      pills.forEach(function(p){ p.setAttribute('aria-pressed', p === btn ? 'true' : 'false'); });
      apply();
    });
  });
  input.addEventListener('input', apply);
  input.addEventListener('keydown', function(e){
    if (e.key === 'Enter'){
      e.preventDefault();
      if (e.isComposing || e.keyCode === 229) return;
      apply();
    } else if (e.key === 'Escape' && (input.value || activeCh !== 0)){
      input.value = '';
      activeCh = 0;
      pills.forEach(function(p){ p.setAttribute('aria-pressed', p.getAttribute('data-chamber') === '0' ? 'true' : 'false'); });
      apply();
    }
  });
  if (form) form.addEventListener('submit', function(e){ e.preventDefault(); apply(); });
  if (clearBtn) clearBtn.addEventListener('click', function(){
    input.value = '';
    activeCh = 0;
    pills.forEach(function(p){ p.setAttribute('aria-pressed', p.getAttribute('data-chamber') === '0' ? 'true' : 'false'); });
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
    var c0 = parseInt(p.get('chamber') || '0', 10) || 0;
    if (q0) input.value = q0;
    if (c0 >= 1 && c0 <= chambers.length){
      activeCh = c0;
      pills.forEach(function(b){ b.setAttribute('aria-pressed', b.getAttribute('data-chamber') === String(c0) ? 'true' : 'false'); });
    }
  } catch (_) {}
  apply();
})();
