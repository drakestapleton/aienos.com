/* retired-consent: compatibility cleanup for older cached pages. No tracking. */
(function () {
  'use strict';
  ['aien-allen-intro-consent', 'aien-allen-intro-seen', 'aien-allen-intro-twclid'].forEach(function (key) {
    try { localStorage.removeItem(key); } catch (_) {}
    try { sessionStorage.removeItem(key); } catch (_) {}
  });
  var dialog = document.getElementById('aien-allen-intro');
  if (dialog) dialog.remove();
  document.querySelectorAll('[data-allen-intro-open], [data-allen-intro-stop]').forEach(function (button) {
    button.remove();
  });
}());
