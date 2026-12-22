import { describe, expect, it } from 'vitest';
import { ENGINES, historyMatches } from './websearch';

describe('websearch', () => {
  it('builds search addresses', () => {
    expect(ENGINES[0].url('a b', 'de')).toBe('https://duckduckgo.com/?q=a%20b');
    expect(ENGINES.find((e) => e.id === 'wikipedia')!.url('Katze', 'de')).toContain('de.wikipedia.org');
  });
  it('filters histories by every word, newest first, once', () => {
    const h1 = [
      { url: 'https://a.org/katze', title: 'Katzen im Winter', at: 1 },
      { url: 'https://b.org', title: 'Hunde', at: 5 }
    ];
    const h2 = [
      { url: 'https://a.org/katze', title: 'Katzen im Winter', at: 9 },
      { url: 'https://c.org/katze-sommer', title: 'Sommer', at: 3 }
    ];
    expect(historyMatches([h1, h2], 'katze').map((p) => p.url)).toEqual(['https://a.org/katze', 'https://c.org/katze-sommer']);
    expect(historyMatches([h1, h2], 'katze winter').map((p) => p.at)).toEqual([9]);
  });
});
