/**
 * The to-do list in the sidebar. Its items are tiddlers in a wiki (by default
 * „Todo“, made on first use), so the list syncs like that wiki: with its
 * MultiWikiServer or its file on the web, and so on to the phone.
 */
import { app } from './app.svelte';
import { wikis } from './wikis.svelte';
import { store } from '../platform';
import { i18n, t } from '../i18n/index.svelte';
import { TODO_TAG, TODO_WIKI, overviewTiddler, sortTodos, todoFields, todoOf, withDone, type Todo, type TodoInput } from '../core/todo';

class TodoState {
  /** The wiki the list lives in. */
  wiki = $state<string>(store.get('todoWiki', TODO_WIKI));
  items = $state<Todo[]>([]);
  showDone = $state<boolean>(store.get('todoShowDone', false));
  busy = $state(false);
  open = $derived(this.items.filter((x) => !x.done));
  done = $derived(this.items.filter((x) => x.done));
  private loaded = false;

  constructor() {
    wikis.onChanged((name) => {
      if (name === this.wiki) void this.load();
    });
  }

  /** The wiki exists (made on first use: a folder wiki in the home folder, with the list as its start page). */
  private async ensure(): Promise<boolean> {
    if (!wikis.recipes.length) await wikis.load();
    if (wikis.recipes.some((r) => r.name === this.wiki)) return true;
    if (this.wiki !== TODO_WIKI) return false;
    const sep = app.home.includes('\\') ? '\\' : '/';
    await app.backend.putWikiRecipe({
      name: TODO_WIKI,
      description: t('todo.wikiDescription'),
      bags: [],
      target: { kind: 'folder', path: `${app.home.replace(/[\\/]+$/, '')}${sep}Todo-Wiki` },
      plugins: true,
      local: false
    });
    await app.backend.wikiUpdateTiddler(TODO_WIKI, overviewTiddler(i18n.lang));
    await app.backend.wikiUpdateTiddler(TODO_WIKI, { title: '$:/DefaultTiddlers', text: `[[${TODO_TAG}]]` });
    await wikis.load();
    return true;
  }

  /** Read the list; the first time also what changed on the web (phone) meanwhile. */
  async load() {
    try {
      if (!(await this.ensure())) {
        this.items = [];
        return;
      }
      const first = !this.loaded;
      this.loaded = true;
      this.items = sortTodos((await app.backend.wikiTagged(this.wiki, TODO_TAG)).map(todoOf));
      if (first) void this.pull();
    } catch (e) {
      app.toast(String(e).replace(/^Error: /, ''), true);
    }
  }

  /** Fetch what was changed on the web or the phone (if the wiki has a web version). */
  async pull() {
    const r = wikis.recipes.find((x) => x.name === this.wiki);
    if (!r?.web || this.busy) return;
    this.busy = true;
    try {
      if (await app.backend.wikiMwsLinked(this.wiki).catch(() => false)) await wikis.mwsSync(this.wiki, true);
      else await wikis.webTakeNewer(this.wiki);
      this.items = sortTodos((await app.backend.wikiTagged(this.wiki, TODO_TAG)).map(todoOf));
    } finally {
      this.busy = false;
    }
  }

  /** After a change: into the wiki and on to the web, gathered for a moment and without a message. */
  private changed() {
    wikis.afterSave(this.wiki, 1500, true);
  }

  async add(i: TodoInput) {
    if (!i.text.trim() && !i.source) return;
    try {
      if (!(await this.ensure())) throw new Error(t('todo.noWiki', { name: this.wiki }));
      const title = await app.backend.wikiAddTiddler(this.wiki, todoFields(i));
      await this.load();
      this.changed();
      return title;
    } catch (e) {
      app.toast(String(e).replace(/^Error: /, ''), true);
    }
  }

  async toggle(x: Todo) {
    const done = !x.done;
    // Ticked at once; the wiki follows.
    this.items = sortTodos(this.items.map((y) => (y.title === x.title ? { ...y, done } : y)));
    try {
      await app.backend.wikiUpdateTiddler(this.wiki, withDone(x.fields, done));
      await this.load();
      this.changed();
    } catch (e) {
      app.toast(String(e).replace(/^Error: /, ''), true);
      await this.load();
    }
  }

  async remove(x: Todo) {
    try {
      const gone = await app.backend.wikiDeleteTiddler(this.wiki, x.title);
      if (!gone) app.toast(t('todo.stillShared', { title: x.title, bag: x.bag }), true);
      await this.load();
      this.changed();
    } catch (e) {
      app.toast(String(e).replace(/^Error: /, ''), true);
    }
  }

  /** All done ones out of the list. */
  async clearDone() {
    for (const x of this.done) await app.backend.wikiDeleteTiddler(this.wiki, x.title).catch(() => false);
    await this.load();
    this.changed();
  }

  setShowDone(on: boolean) {
    this.showDone = on;
    store.set('todoShowDone', on);
  }

  /** Another wiki holds the list. */
  async setWiki(name: string) {
    this.wiki = name || TODO_WIKI;
    store.set('todoWiki', this.wiki);
    this.loaded = false;
    await this.load();
  }

  /** The list's wiki in the web panel (it saves back from there). */
  openWiki() {
    void wikis.openStory(this.wiki);
  }
}

export const todo = new TodoState();
