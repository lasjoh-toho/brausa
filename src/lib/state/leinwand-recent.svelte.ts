/**
 * The last Leinwand views (folder or project with its open windows), newest
 * first. A long click on the Leinwand button shows them as a dropdown.
 */
import { app } from './app.svelte';
import { store } from '../platform';
import { recordRecent, type RecentView } from '../core/leinwand';

class LeinwandRecent {
  list = $state<RecentView[]>(store.get('leinwandRecent', []));
  /** Where the dropdown is open (screen point), null: closed. */
  menu = $state<{ x: number; y: number } | null>(null);

  record(v: Omit<RecentView, 'at'>) {
    this.list = recordRecent(this.list, { ...v, at: Date.now() });
    store.set('leinwandRecent', this.list);
  }

  forget(key: string) {
    this.list = this.list.filter((x) => x.key !== key);
    store.set('leinwandRecent', this.list);
  }

  async open(v: RecentView) {
    this.menu = null;
    if (v.project) {
      if (!app.projects.some((p) => p.id === v.project)) return this.forget(v.key);
      await app.openProject(v.project);
    } else if (v.path) {
      await app.navigate(v.path);
    }
    if (app.view !== 'leinwand') app.setView('leinwand');
  }
}

export const leinwandRecent = new LeinwandRecent();
