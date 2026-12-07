/**
 * Which panels are open next to the Finder. Besides the sidebar at most two
 * areas share the window, the Finder included: opening a panel closes the
 * others. A right click on a panel's button opens it in place of the Finder,
 * on the left or the right; then one more panel can stand beside it.
 */
import { store } from '../platform';
import { nextPanels, type PanelId, type Instead } from '../core/panels';

export type { PanelId, Instead } from '../core/panels';

class Panels {
  /** A panel shown in place of the Finder, and on which side of the other panel. */
  instead = $state<Instead | null>(store.get('panelInstead', null));
  /** The small menu of a panel button (right click). */
  menu = $state<{ id: PanelId; x: number; y: number; open: () => void } | null>(null);
  private closers = new Map<PanelId, () => void>();
  private openNow = new Map<PanelId, () => boolean>();
  private others: (() => void)[] = [];

  /** Each panel says how it closes and whether it is open (registered by its state). */
  register(id: PanelId, isOpen: () => boolean, close: () => void) {
    this.openNow.set(id, isOpen);
    this.closers.set(id, close);
  }

  /** Overlays that count as an area too (the launcher's spread stack): closed when a panel opens. */
  onOpen(close: () => void) {
    this.others.push(close);
  }

  isOpen(id: PanelId) {
    return this.openNow.get(id)?.() ?? false;
  }

  /** `id` was just opened: the panels that no longer fit close. */
  opened(id: PanelId) {
    const open = [...this.openNow.keys()].filter((p) => p !== id && this.isOpen(p));
    const { close, instead } = nextPanels(open, id, this.instead);
    for (const p of close) this.closers.get(p)?.();
    this.setInstead(instead);
    for (const c of this.others) c();
  }

  /** At start: panels left open from before (several, from older versions) shrink to what fits. */
  tidy() {
    const open = [...this.openNow.keys()].filter((p) => this.isOpen(p));
    const keep = this.instead && open.includes(this.instead.id) ? [this.instead.id, ...open.filter((p) => p !== this.instead!.id).slice(0, 1)] : open.slice(0, 1);
    for (const p of open) if (!keep.includes(p)) this.closers.get(p)?.();
    if (this.instead && !keep.includes(this.instead.id)) this.setInstead(null);
  }

  /** `id` was closed: when it stood in place of the Finder, the Finder comes back. */
  closed(id: PanelId) {
    if (this.instead?.id === id) this.setInstead(null);
  }

  /** Open `id` in place of the Finder (on the left or right), or beside it again (`side` null). */
  place(id: PanelId, side: 'left' | 'right' | null, open: () => void) {
    this.menu = null;
    // Next to the Finder again: the Finder comes back, and the panels that no longer fit close.
    if (side === null) {
      if (this.instead?.id === id) this.setInstead(null);
      if (!this.isOpen(id)) open();
      else this.opened(id);
      return;
    }
    if (this.instead && this.instead.id !== id) this.closers.get(this.instead.id)?.();
    this.setInstead({ id, side });
    if (!this.isOpen(id)) open();
    else this.opened(id);
  }

  /** The Finder (or the project board) is hidden: a panel stands in its place. */
  get finderHidden() {
    return !!this.instead && this.isOpen(this.instead.id);
  }

  showMenu(id: PanelId, ev: MouseEvent, open: () => void) {
    ev.preventDefault();
    this.menu = { id, x: ev.clientX, y: ev.clientY, open };
  }

  private setInstead(v: Instead | null) {
    if (JSON.stringify(v) === JSON.stringify(this.instead)) return;
    this.instead = v;
    store.set('panelInstead', v);
  }
}

export const panels = new Panels();
