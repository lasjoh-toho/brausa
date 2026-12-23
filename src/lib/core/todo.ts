/**
 * The to-do list: tiddlers tagged „Todo“ in a wiki, so the list syncs like any
 * wiki (MultiWikiServer, store.php) and can be read and ticked off on the phone.
 * Done = also tagged „erledigt“, which TiddlyWiki's own checkbox widget sets.
 */

export const TODO_TAG = 'Todo';
export const DONE_TAG = 'erledigt';
/** The wiki the list lives in unless another one is chosen. */
export const TODO_WIKI = 'Todo';

export type Fields = Record<string, string>;

export interface Todo {
  title: string;
  /** The page or file it came from. */
  source: string;
  done: boolean;
  /** TiddlyWiki dates (YYYYMMDDhhmmssmmm). */
  created: string;
  modified: string;
  /** The bag it lives in. */
  bag: string;
  fields: Fields;
}

/** A TiddlyWiki list field (`a [[b c]] d`) as its items. */
export function parseList(s: string | undefined): string[] {
  const out: string[] = [];
  const re = /\[\[([^\]]*)\]\]|(\S+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(s ?? ''))) out.push(m[1] ?? m[2]);
  return out;
}

export function stringifyList(items: string[]): string {
  return items.map((t) => (/\s/.test(t) ? `[[${t}]]` : t)).join(' ');
}

export function todoOf(t: { fields: Fields; bag: string }): Todo {
  const f = t.fields;
  return {
    title: f.title,
    source: f.source ?? '',
    done: parseList(f.tags).includes(DONE_TAG),
    created: f.created ?? '',
    modified: f.modified ?? '',
    bag: t.bag,
    fields: f
  };
}

/** The tiddler with the done tag set or taken away. */
export function withDone(f: Fields, done: boolean): Fields {
  const tags = parseList(f.tags).filter((t) => t !== DONE_TAG);
  if (done) tags.push(DONE_TAG);
  return { ...f, tags: stringifyList(tags) };
}

/** Open ones first, newest on top; done ones below, the last ticked off on top. */
export function sortTodos(list: Todo[]): Todo[] {
  const key = (t: Todo) => (t.done ? t.modified || t.created : t.created);
  return [...list].sort((a, b) => Number(a.done) - Number(b.done) || key(b).localeCompare(key(a)) || a.title.localeCompare(b.title));
}

/** A dropped piece of text as a title: its first line, at most `max` characters. */
export function titleFor(text: string, max = 100): string {
  const line = text.split(/\r?\n/).map((l) => l.replace(/\s+/g, ' ').trim()).find(Boolean) ?? '';
  return line.length > max ? line.slice(0, max - 1).trimEnd() + '…' : line;
}

/** What goes into the list: typed text, a piece of a page or a document, a link, a file. */
export interface TodoInput {
  text: string;
  /** Web address or local path it came from. */
  source?: string;
  /** Name of the page or file. */
  sourceTitle?: string;
}

/** The link in wiki text: a web address as such, a local path as a file link. */
export function sourceLink(source: string, label?: string): string {
  if (!source) return '';
  const web = /^[a-z][a-z0-9+.-]*:/i.test(source) && !/^[a-z]:[\\/]/i.test(source);
  const href = web ? source : 'file://' + encodeURI(source.replace(/\\/g, '/'));
  const name = (label || source).replace(/[|\]]/g, ' ').trim();
  return `[ext[${name}|${href}]]`;
}

/** A new to-do as a tiddler: the first line is the title, the whole text and the source below. */
export function todoFields(i: TodoInput): Fields {
  const text = i.text.trim();
  const title = titleFor(text) || i.sourceTitle?.trim() || i.source || 'Todo';
  const quote = text && text.replace(/\s+/g, ' ') !== title ? `<<<\n${text}\n<<<` : '';
  const link = i.source ? sourceLink(i.source, i.sourceTitle) : '';
  return {
    title: title.replace(/[[\]{}|]/g, ''),
    tags: TODO_TAG,
    text: [quote, link].filter(Boolean).join('\n\n'),
    ...(i.source ? { source: i.source } : {})
  };
}

/** Short form of where a to-do came from: the site, or the file's name. */
export function sourceLabel(source: string): string {
  if (!source) return '';
  try {
    const u = new URL(source);
    if (u.protocol === 'http:' || u.protocol === 'https:') return u.hostname.replace(/^www\./, '');
  } catch {
    // A path.
  }
  return source.split(/[\\/]/).filter(Boolean).pop() ?? source;
}

/** The list as the wiki shows it (on the phone too): open ones to tick off, a field for new ones, the done ones folded away. */
export function overviewTiddler(lang: 'de' | 'en'): Fields {
  const de = lang === 'de';
  const row = `<div class="brausa-todo"><$checkbox tag="${DONE_TAG}"> <$link/></$checkbox><$list filter="[all[current]has[source]]" variable="_"> <a href={{!!source}} target="_blank" rel="noopener">↗</a></$list></div>`;
  return {
    title: TODO_TAG,
    text: [
      `<$edit-text tiddler="$:/temp/brausa/new-todo" tag="input" placeholder="${de ? 'Neue Aufgabe' : 'New to-do'}" default=""/>`,
      `<$reveal type="nomatch" state="$:/temp/brausa/new-todo" text=""><$button>`,
      `<$action-createtiddler $basetitle={{$:/temp/brausa/new-todo}} tags="${TODO_TAG}"/><$action-deletetiddler $tiddler="$:/temp/brausa/new-todo"/>+</$button></$reveal>`,
      '',
      `<$list filter="[tag[${TODO_TAG}]!tag[${DONE_TAG}]!sort[created]]">`,
      row,
      '</$list>',
      '',
      `<details><summary>${de ? 'Erledigt' : 'Done'} (<$count filter="[tag[${TODO_TAG}]tag[${DONE_TAG}]]"/>)</summary>`,
      '',
      `<$list filter="[tag[${TODO_TAG}]tag[${DONE_TAG}]!sort[modified]]">`,
      row,
      '</$list>',
      '</details>'
    ].join('\n')
  };
}
