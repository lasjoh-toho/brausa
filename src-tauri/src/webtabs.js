// brausa: links that want a new window (target="_blank", Ctrl/Cmd or middle click, window.open)
// open as a tab of the web panel. The page cannot talk to brausa, so it asks by navigating to an
// address brausa catches (and cancels) before the page is left.
(() => {
  if (window.__brausaTabsInit || window.top !== window) return;
  window.__brausaTabsInit = true;
  const ask = (url) => {
    try {
      const u = new URL(url, location.href);
      if (!/^https?:$/.test(u.protocol)) return false;
      location.href = 'http://brausa-newtab.invalid/?u=' + encodeURIComponent(u.href);
      return true;
    } catch (_) {
      return false;
    }
  };
  const open = (e) => {
    const a = e.target && e.target.closest && e.target.closest('a[href]');
    if (!a || e.defaultPrevented) return;
    const wants = a.target === '_blank' || e.ctrlKey || e.metaKey || e.button === 1;
    if (wants && ask(a.href)) {
      e.preventDefault();
      e.stopPropagation();
    }
  };
  addEventListener('click', open, true);
  addEventListener('auxclick', (e) => e.button === 1 && open(e), true);
  // Full screen from the page (e.g. TiddlyWiki's button) does nothing in a panel: brausa does it instead.
  const screen = () => {
    location.href = 'http://brausa-newtab.invalid/?fullscreen=1';
    return Promise.resolve();
  };
  for (const k of ['requestFullscreen', 'webkitRequestFullscreen', 'webkitRequestFullScreen']) {
    try {
      Element.prototype[k] = screen;
    } catch (_) {}
  }
  for (const k of ['exitFullscreen', 'webkitExitFullscreen', 'webkitCancelFullScreen']) {
    try {
      document[k] = screen;
    } catch (_) {}
  }
  // ⌘K / Ctrl+K: the tab list with its search (the page has the keyboard, so brausa is asked).
  addEventListener(
    'keydown',
    (e) => {
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        e.stopPropagation();
        location.href = 'http://brausa-newtab.invalid/?tabs=1';
      }
    },
    true
  );
  // When the reader last scrolled (wheel, touch, keys): brausa hides its bars only then,
  // not when the page scrolls itself (TiddlyWiki does on start and when it opens a tiddler).
  const input = () => (window.__brausaInput = Date.now());
  for (const k of ['wheel', 'touchmove']) addEventListener(k, input, { capture: true, passive: true });
  const SCROLL_KEYS = /^(PageDown|PageUp|ArrowDown|ArrowUp|Home|End| )$/;
  addEventListener(
    'keydown',
    (e) => {
      const t = e.target;
      const typing = t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));
      if (!typing && SCROLL_KEYS.test(e.key)) input();
    },
    { capture: true, passive: true }
  );
  const orig = window.open;
  window.open = function (url, name, features) {
    if (url && ask(String(url))) return null;
    return orig ? orig.call(window, url, name, features) : null;
  };
})();
