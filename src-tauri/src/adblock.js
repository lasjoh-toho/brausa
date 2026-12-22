// brausa's simple ad blocker for the web panel (runs before every page).
// The panel is a system webview without extensions, so this is no uBlock:
// it stops scripts, frames and images of common ad and tracking networks
// that pages insert later, and hides the usual ad containers.
(() => {
  // Filled in by shield.rs (the same list the request layer uses).
  const HOSTS = __HOSTS__;
  const bad = (url) => {
    try {
      const h = new URL(url, location.href).hostname;
      if (HOSTS.some((d) => location.hostname === d || location.hostname.endsWith('.' + d))) return false;
      return HOSTS.some((d) => h === d || h.endsWith('.' + d));
    } catch {
      return false;
    }
  };
  const blocked = (n) =>
    n && n.nodeType === 1 && /^(SCRIPT|IFRAME|IMG)$/.test(n.tagName) && bad(n.src || n.getAttribute('src') || '');
  for (const m of ['appendChild', 'insertBefore', 'replaceChild']) {
    const orig = Node.prototype[m];
    Node.prototype[m] = function (n, ...rest) {
      if (blocked(n)) return n;
      return orig.call(this, n, ...rest);
    };
  }
  const css = __CSS__ + '{display:none!important}';
  const style = () => {
    if (document.getElementById('brausa-adblock')) return;
    const s = document.createElement('style');
    s.id = 'brausa-adblock';
    s.textContent = css;
    (document.head || document.documentElement).appendChild(s);
  };
  if (document.documentElement) style();
  document.addEventListener('DOMContentLoaded', () => {
    style();
    for (const n of document.querySelectorAll('script[src],iframe[src],img[src]')) if (blocked(n)) n.remove();
  });
})();
