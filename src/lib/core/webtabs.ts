/**
 * Tabs, workspaces and hidden elements of the web panel (ideas from the Search
 * browser): pure helpers, so they can be tested without the app.
 */

/** A workspace: its tabs, and its own cookies, logins and storage. '' is the first one. */
export interface WebSpace {
  id: string;
  name: string;
}

export interface TabLike {
  id: number;
  url: string;
  title: string;
  space: string;
  /** No webview: the page is loaded again when the tab is shown. */
  asleep: boolean;
  /** Last time the tab was on screen (ms). */
  used: number;
  /** Stays awake whatever the sleep setting says. */
  awake?: boolean;
  /** Pinned: a square at the top of the list (as in Search), kept for good. */
  pinned?: boolean;
}

/** Hidden elements: per site (host without www.) a list of CSS selectors. */
export type HiddenRules = Record<string, string[]>;

export const FIRST_SPACE: WebSpace = { id: '', name: '' };

/** The site a rule belongs to: the host name without a leading "www.". */
export function siteOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

export function addHidden(rules: HiddenRules, site: string, selector: string): HiddenRules {
  const sel = selector.trim();
  if (!site || !sel) return rules;
  const list = rules[site] ?? [];
  if (list.includes(sel)) return rules;
  return { ...rules, [site]: [...list, sel] };
}

/** Rules that apply on `site` (its own and those of parent domains). */
export function hiddenOn(rules: HiddenRules, site: string): string[] {
  return Object.entries(rules)
    .filter(([h]) => site === h || site.endsWith('.' + h))
    .flatMap(([, l]) => l);
}

/** Shows everything on `site` again (its own and its parent domains' rules go). */
export function clearHidden(rules: HiddenRules, site: string): HiddenRules {
  return Object.fromEntries(Object.entries(rules).filter(([h]) => !(site === h || site.endsWith('.' + h))));
}

/**
 * Tabs to put to sleep: the ones not shown for `minutes` (0: never by time), and
 * beyond `maxAwake` the ones used longest ago. The shown tab and those kept awake stay.
 */
export function sleepers(tabs: TabLike[], active: number, now: number, minutes: number, maxAwake: number): number[] {
  const candidates = tabs.filter((t) => !t.asleep && t.id !== active && !t.awake && t.url);
  const out = new Set<number>();
  if (minutes > 0) for (const t of candidates) if (now - t.used >= minutes * 60_000) out.add(t.id);
  const awake = tabs.filter((t) => !t.asleep && t.url && !out.has(t.id)).length;
  if (maxAwake > 0 && awake > maxAwake) {
    const rest = candidates.filter((t) => !out.has(t.id)).sort((a, b) => a.used - b.used);
    for (const t of rest.slice(0, awake - maxAwake)) out.add(t.id);
  }
  return [...out];
}

/** Tabs whose title or address contains every word of `query`. */
export function filterTabs<T extends TabLike>(tabs: T[], query: string): T[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return tabs;
  return tabs.filter((t) => {
    const hay = (t.title + ' ' + t.url).toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

/** Tabs worth keeping for the next start: web pages (a local site's address changes every run). */
export function keepable<T extends TabLike & { local: unknown }>(tabs: T[]): Pick<TabLike, 'id' | 'url' | 'title' | 'space' | 'awake' | 'pinned'>[] {
  return tabs
    .filter((t) => !t.local && /^https?:\/\//.test(t.url) && !/^https?:\/\/127\.0\.0\.1[:/]/.test(t.url))
    .map(({ id, url, title, space, awake, pinned }) => ({ id, url, title, space, ...(awake ? { awake } : {}), ...(pinned ? { pinned } : {}) }));
}

/** The same page: equal but for the #fragment (a TiddlyWiki writes its story there) and a final slash. */
export function sameUrl(a: string, b: string): boolean {
  const norm = (u: string) => u.split('#')[0].replace(/\/+$/, '');
  return !!a && !!b && norm(a) === norm(b);
}

/** One tab per page and workspace: later copies go (a pinned one is kept first). */
export function dedupe<T extends TabLike>(tabs: T[]): T[] {
  const sorted = [...tabs].sort((x, y) => Number(!!y.pinned) - Number(!!x.pinned));
  const keep = new Set<number>();
  const seen: T[] = [];
  for (const t of sorted) {
    if (t.url && seen.some((s) => s.space === t.space && sameUrl(s.url, t.url))) continue;
    seen.push(t);
    keep.add(t.id);
  }
  return tabs.filter((t) => keep.has(t.id));
}

/** Moves tab `id` in front of tab `before` (to the end with null). */
export function moveTab<T extends TabLike>(tabs: T[], id: number, before: number | null): T[] {
  const tab = tabs.find((t) => t.id === id);
  if (!tab || id === before) return tabs;
  const rest = tabs.filter((t) => t.id !== id);
  const i = before === null ? rest.length : rest.findIndex((t) => t.id === before);
  return [...rest.slice(0, i < 0 ? rest.length : i), tab, ...rest.slice(i < 0 ? rest.length : i)];
}

/** A new workspace id (letters and digits; also its folder name). */
export function newSpaceId(taken: string[]): string {
  for (let i = 1; ; i++) {
    const id = 'space' + i;
    if (!taken.includes(id)) return id;
  }
}
