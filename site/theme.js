// Applies the saved light or dark choice before the page paints, and wires
// the header toggle. With nothing saved, the page follows the system theme.
(function () {
  var root = document.documentElement;
  var saved = null;
  try { saved = localStorage.getItem('textpier-theme'); } catch (e) {}
  if (saved === 'light' || saved === 'dark') root.setAttribute('data-theme', saved);

  function current() {
    var set = root.getAttribute('data-theme');
    if (set) return set;
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }

  function label(button) {
    var next = current() === 'dark' ? 'light' : 'dark';
    button.setAttribute('aria-label', 'Switch to ' + next + ' theme');
    button.setAttribute('title', 'Switch to ' + next + ' theme');
  }

  document.addEventListener('DOMContentLoaded', function () {
    var button = document.getElementById('theme-toggle');
    if (!button) return;
    label(button);
    button.addEventListener('click', function () {
      var next = current() === 'dark' ? 'light' : 'dark';
      root.setAttribute('data-theme', next);
      try { localStorage.setItem('textpier-theme', next); } catch (e) {}
      label(button);
    });
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', function () { label(button); });
  });
})();
