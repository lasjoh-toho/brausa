import type { WebPage } from './web';

/** Search engines offered under the search field (Return with words typed). */
export interface Engine {
  id: string;
  name: string;
  url: (q: string, lang: string) => string;
}

const q = encodeURIComponent;

export const ENGINES: Engine[] = [
  { id: 'ddg', name: 'DuckDuckGo', url: (s) => 'https://duckduckgo.com/?q=' + q(s) },
  { id: 'google', name: 'Google', url: (s) => 'https://www.google.com/search?q=' + q(s) },
  { id: 'startpage', name: 'Startpage', url: (s) => 'https://www.startpage.com/do/search?q=' + q(s) },
  { id: 'ecosia', name: 'Ecosia', url: (s) => 'https://www.ecosia.org/search?q=' + q(s) },
  { id: 'wikipedia', name: 'Wikipedia', url: (s, lang) => `https://${lang === 'de' ? 'de' : 'en'}.wikipedia.org/w/index.php?search=${q(s)}` },
  { id: 'youtube', name: 'YouTube', url: (s) => 'https://www.youtube.com/results?search_query=' + q(s) }
];

/** Pages of all histories that contain every word typed (in title or address), newest first, each once. */
export function historyMatches(histories: WebPage[][], query: string, max = 200): WebPage[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const seen = new Map<string, WebPage>();
  for (const h of histories)
    for (const p of h) {
      const old = seen.get(p.url);
      if (!old || old.at < p.at) seen.set(p.url, p);
    }
  return [...seen.values()]
    .filter((p) => {
      const hay = (p.title + ' ' + p.url).toLowerCase();
      return words.every((w) => hay.includes(w));
    })
    .sort((a, b) => b.at - a.at)
    .slice(0, max);
}
