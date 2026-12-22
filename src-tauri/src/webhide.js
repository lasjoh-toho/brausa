// brausa: elements the user hid on a site stay hidden there, before the page draws
// (an idea from the Search browser). __brausaPick() lets the user choose one: the
// element under the pointer is outlined, ↑/↓ widens or narrows the choice, a click
// hides it, Esc cancels. The page cannot talk to brausa, so it asks by navigating to
// an address brausa catches (and cancels) before the page is left (as webtabs.js).
(() => {
  if (window.__brausaHideInit) return;
  window.__brausaHideInit = true;
  // Filled in by shield.rs: { "example.org": ["#banner", ".newsletter"] }.
  const RULES = __RULES__;
  const site = location.hostname.replace(/^www\./, '');
  const mine = [];
  for (const host of Object.keys(RULES)) {
    if (site === host || site.endsWith('.' + host)) mine.push(...RULES[host]);
  }
  if (mine.length) {
    const css = mine.map((s) => s + '{display:none!important}').join('\n');
    const put = () => {
      if (document.getElementById('brausa-hidden')) return;
      const s = document.createElement('style');
      s.id = 'brausa-hidden';
      s.textContent = css;
      (document.head || document.documentElement).appendChild(s);
    };
    if (document.documentElement) put();
    document.addEventListener('DOMContentLoaded', put);
  }
  if (window.top !== window) return;

  const generated = (s) => /\d{3,}|[a-f0-9]{8,}|^(css|sc|jsx|svelte|emotion)-/i.test(s);
  const esc = (s) => (window.CSS && CSS.escape ? CSS.escape(s) : s.replace(/[^\w-]/g, '\\$&'));
  const step = (el) => {
    let s = el.tagName.toLowerCase();
    const cls = [...el.classList].filter((c) => !generated(c)).slice(0, 2);
    if (cls.length) s += cls.map((c) => '.' + esc(c)).join('');
    const p = el.parentElement;
    if (p) {
      const same = [...p.children].filter((c) => c.matches(s));
      if (same.length > 1) s += `:nth-of-type(${[...p.children].filter((c) => c.tagName === el.tagName).indexOf(el) + 1})`;
    }
    return s;
  };
  /** A CSS selector for `el`, as short as it can be while still finding it. */
  const selector = (el) => {
    if (el.id && !generated(el.id)) return '#' + esc(el.id);
    const parts = [];
    for (let n = el; n && n.nodeType === 1 && n !== document.documentElement; n = n.parentElement) {
      if (n !== el && n.id && !generated(n.id)) {
        parts.unshift('#' + esc(n.id));
        break;
      }
      parts.unshift(step(n));
      const s = parts.join(' > ');
      try {
        if (document.querySelectorAll(s).length === 1) return s;
      } catch (_) {}
    }
    return parts.join(' > ');
  };

  window.__brausaPick = (hint) => {
    if (window.__brausaPicking) return;
    window.__brausaPicking = true;
    const box = document.createElement('div');
    box.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;border:2px solid #e0533d;background:rgba(224,83,61,.15);border-radius:3px;transition:all .06s';
    const bar = document.createElement('div');
    bar.style.cssText = 'position:fixed;z-index:2147483647;left:50%;top:10px;transform:translateX(-50%);padding:7px 14px;border-radius:9px;background:#222;color:#fff;font:13px system-ui,sans-serif;box-shadow:0 4px 18px rgba(0,0,0,.3);pointer-events:none';
    bar.textContent = hint || 'Click an element to hide it on this site · ↑ larger · Esc cancels';
    document.documentElement.append(box, bar);
    let cur = null;
    let chain = [];
    const show = (el) => {
      cur = el;
      if (!el) return (box.style.display = 'none');
      const r = el.getBoundingClientRect();
      Object.assign(box.style, { display: 'block', left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px' });
    };
    const move = (e) => {
      const el = document.elementFromPoint(e.clientX, e.clientY);
      // After ↑ the wider choice stays while the pointer is inside it.
      if (el && el !== box && el !== bar && el !== cur && !(chain.length && cur && cur.contains(el))) {
        chain = [];
        show(el);
      }
    };
    const stop = () => {
      window.__brausaPicking = false;
      removeEventListener('mousemove', move, true);
      removeEventListener('click', click, true);
      removeEventListener('keydown', key, true);
      box.remove();
      bar.remove();
    };
    const click = (e) => {
      e.preventDefault();
      e.stopPropagation();
      const el = cur;
      stop();
      if (!el || el === document.body || el === document.documentElement) return;
      const sel = selector(el);
      el.style.setProperty('display', 'none', 'important');
      location.href = 'http://brausa-newtab.invalid/?hide=' + encodeURIComponent(sel) + '&site=' + encodeURIComponent(site);
    };
    const key = (e) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        stop();
      } else if (e.key === 'ArrowUp' && cur && cur.parentElement && cur.parentElement !== document.body) {
        e.preventDefault();
        chain.push(cur);
        show(cur.parentElement);
      } else if (e.key === 'ArrowDown' && chain.length) {
        e.preventDefault();
        show(chain.pop());
      }
    };
    addEventListener('mousemove', move, true);
    addEventListener('click', click, true);
    addEventListener('keydown', key, true);
  };
})();
