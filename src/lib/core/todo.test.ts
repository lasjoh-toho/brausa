import { describe, expect, it } from 'vitest';
import { overviewTiddler, parseList, sortTodos, sourceLabel, sourceLink, stringifyList, titleFor, todoFields, todoOf, withDone } from './todo';

describe('to-do list', () => {
  it('reads and writes TiddlyWiki tag lists', () => {
    expect(parseList('Todo [[zu Hause]] erledigt')).toEqual(['Todo', 'zu Hause', 'erledigt']);
    expect(parseList(undefined)).toEqual([]);
    expect(stringifyList(['Todo', 'zu Hause'])).toBe('Todo [[zu Hause]]');
  });

  it('ticks off with the tag TiddlyWiki’s checkbox uses, and back', () => {
    const f = { title: 'Brot', tags: '[[zu Hause]] Todo' };
    const done = withDone(f, true);
    expect(done.tags).toBe('[[zu Hause]] Todo erledigt');
    expect(todoOf({ fields: done, bag: 'wiki-Todo' }).done).toBe(true);
    expect(withDone(done, false).tags).toBe('[[zu Hause]] Todo');
    expect(f.tags).toBe('[[zu Hause]] Todo');
  });

  it('turns a dropped piece of a page into a to-do with its link', () => {
    const f = todoFields({ text: '  Die Steuer bis\n Freitag abgeben  \n\nmehr', source: 'https://example.org/a', sourceTitle: 'Amt | Seite' });
    expect(f.title).toBe('Die Steuer bis');
    expect(f.tags).toBe('Todo');
    expect(f.source).toBe('https://example.org/a');
    expect(f.text).toBe('<<<\nDie Steuer bis\n Freitag abgeben  \n\nmehr\n<<<\n\n[ext[Amt   Seite|https://example.org/a]]');
    // A short line is the title alone, no quote.
    expect(todoFields({ text: 'Brot [kaufen]' })).toEqual({ title: 'Brot kaufen', tags: 'Todo', text: '' });
    // A link without text: the page's name.
    expect(todoFields({ text: '', source: 'https://x.de/', sourceTitle: 'X' }).title).toBe('X');
  });

  it('links files as file links', () => {
    expect(sourceLink('/Users/jo/Brief A.pdf', 'Brief A.pdf')).toBe('[ext[Brief A.pdf|file:///Users/jo/Brief%20A.pdf]]');
    expect(sourceLink('C:\\Daten\\x.txt')).toBe('[ext[C:\\Daten\\x.txt|file://C:/Daten/x.txt]]');
    expect(sourceLabel('https://www.example.org/x?y')).toBe('example.org');
    expect(sourceLabel('/Users/jo/Brief.pdf')).toBe('Brief.pdf');
  });

  it('keeps titles short', () => {
    expect(titleFor('a'.repeat(120)).length).toBe(100);
    expect(titleFor('\n\n  zweite   Zeile ')).toBe('zweite Zeile');
  });

  it('sorts open ones first, newest on top', () => {
    const t = (title: string, created: string, done = false, modified = created) => todoOf({ fields: { title, created, modified, tags: done ? 'Todo erledigt' : 'Todo' }, bag: 'b' });
    const list = sortTodos([t('alt', '2026010100'), t('fertig', '2026010300', true, '2026010500'), t('neu', '2026010200'), t('früher fertig', '2026010400', true)]);
    expect(list.map((x) => x.title)).toEqual(['neu', 'alt', 'fertig', 'früher fertig']);
  });

  it('shows the list in the wiki with checkboxes', () => {
    const o = overviewTiddler('de');
    expect(o.title).toBe('Todo');
    expect(o.text).toContain('[tag[Todo]!tag[erledigt]!sort[created]]');
    expect(o.text).toContain('<$checkbox tag="erledigt">');
    expect(o.text).toContain('Neue Aufgabe');
  });
});
