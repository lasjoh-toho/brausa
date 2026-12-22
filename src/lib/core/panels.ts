/**
 * The rule for panels next to the Finder: besides the sidebar at most two areas,
 * the Finder included. A panel may stand in place of the Finder (`instead`);
 * then one more panel fits beside it.
 */

/** side: the second file pane · web: browser / reader · files, notes, stories: the project board's panels · zones: drop zones and tags on the right. */
export type PanelId = 'side' | 'web' | 'files' | 'notes' | 'stories' | 'zones';

export interface Instead {
  id: PanelId;
  side: 'left' | 'right';
}

/** `id` opens while `open` are open: which of them close, and what stands in place of the Finder then. */
export function nextPanels(open: PanelId[], id: PanelId, instead: Instead | null): { close: PanelId[]; instead: Instead | null } {
  // Opening in place of the Finder: one other panel stays beside it.
  if (instead?.id === id) return { close: open.slice(1), instead };
  // A panel in place of the Finder stays.
  const keep = instead && instead.id !== id && open.includes(instead.id) ? instead.id : null;
  const close = open.filter((p) => p !== keep);
  return { close, instead: keep || instead?.id === id ? instead : null };
}
