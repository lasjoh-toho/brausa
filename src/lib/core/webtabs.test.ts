import { describe, expect, it } from 'vitest';
import { addHidden, clearHidden, dedupe, filterTabs, hiddenOn, keepable, moveTab, newSpaceId, sameUrl, siteOf, sleepers, type TabLike } from './webtabs';

const tab = (id: number, used: number, more: Partial<TabLike> = {}): TabLike => ({ id, url: 'https://a.de/' + id, title: 'T' + id, space: '', asleep: false, used, ...more });

describe('hidden elements', () => {
  it('keeps rules per site without www', () => {
    expect(siteOf('https://www.spiegel.de/x')).toBe('spiegel.de');
    expect(siteOf('nonsense')).toBe('');
    let r = addHidden({}, 'spiegel.de', '#banner');
    r = addHidden(r, 'spiegel.de', '#banner');
    r = addHidden(r, 'spiegel.de', ' .nl ');
    expect(r).toEqual({ 'spiegel.de': ['#banner', '.nl'] });
    expect(addHidden(r, '', 'x')).toBe(r);
  });

  it('applies parent-domain rules and clears them', () => {
    const r = { 'example.org': ['#a'], 'news.example.org': ['#b'], 'other.de': ['#c'] };
    expect(hiddenOn(r, 'news.example.org')).toEqual(['#a', '#b']);
    expect(hiddenOn(r, 'example.org')).toEqual(['#a']);
    expect(clearHidden(r, 'news.example.org')).toEqual({ 'other.de': ['#c'] });
  });
});

describe('sleeping tabs', () => {
  const now = 100 * 60_000;
  it('sends tabs to sleep after the set minutes, never the shown one', () => {
    const tabs = [tab(1, 0), tab(2, now - 5 * 60_000), tab(3, 0)];
    expect(sleepers(tabs, 3, now, 10, 0)).toEqual([1]);
    expect(sleepers(tabs, 3, now, 0, 0)).toEqual([]);
  });

  it('keeps at most maxAwake tabs awake, the oldest go first', () => {
    const tabs = [tab(1, 30), tab(2, 10), tab(3, 20), tab(4, 40), tab(5, 0, { awake: true })];
    expect(sleepers(tabs, 4, now, 0, 3).sort()).toEqual([2, 3]);
  });

  it('ignores sleeping and empty tabs', () => {
    const tabs = [tab(1, 0, { asleep: true }), tab(2, 0, { url: '' })];
    expect(sleepers(tabs, 9, now, 1, 1)).toEqual([]);
  });
});

describe('tab list', () => {
  it('filters by every word in title or address', () => {
    const tabs = [tab(1, 0, { title: 'Wetter Rom' }), tab(2, 0, { title: 'Nachrichten', url: 'https://zeit.de' })];
    expect(filterTabs(tabs, 'rom wetter').map((t) => t.id)).toEqual([1]);
    expect(filterTabs(tabs, 'zeit').map((t) => t.id)).toEqual([2]);
    expect(filterTabs(tabs, '  ')).toHaveLength(2);
  });

  it('keeps only web pages for the next start', () => {
    const tabs = [
      { ...tab(1, 0), local: null },
      { ...tab(2, 0, { url: 'http://127.0.0.1:4000/abc/' }), local: null },
      { ...tab(3, 0), local: { root: '/x' } },
      { ...tab(4, 0, { awake: true, space: 'space1' }), local: null }
    ];
    expect(keepable(tabs)).toEqual([
      { id: 1, url: 'https://a.de/1', title: 'T1', space: '' },
      { id: 4, url: 'https://a.de/4', title: 'T4', space: 'space1', awake: true }
    ]);
  });

  it('names new workspaces', () => {
    expect(newSpaceId(['', 'space1'])).toBe('space2');
  });
});

describe('one tab per page', () => {
  it('treats fragments and a final slash as the same page', () => {
    expect(sameUrl('https://szen.io/Geschichte/#Start', 'https://szen.io/Geschichte')).toBe(true);
    expect(sameUrl('https://szen.io/a', 'https://szen.io/b')).toBe(false);
    expect(sameUrl('', '')).toBe(false);
  });

  it('drops copies of a page in the same workspace, keeps a pinned one', () => {
    const tabs = [
      tab(1, 0, { url: 'https://szen.io/Geschichte/' }),
      tab(2, 0, { url: 'https://szen.io/Geschichte/#x', pinned: true }),
      tab(3, 0, { url: 'https://szen.io/Geschichte/', space: 'space1' }),
      tab(4, 0, { url: 'https://zeit.de' })
    ];
    expect(dedupe(tabs).map((t) => t.id)).toEqual([2, 3, 4]);
  });

  it('moves tabs', () => {
    const tabs = [tab(1, 0), tab(2, 0), tab(3, 0)];
    expect(moveTab(tabs, 3, 1).map((t) => t.id)).toEqual([3, 1, 2]);
    expect(moveTab(tabs, 1, null).map((t) => t.id)).toEqual([2, 3, 1]);
  });
});
