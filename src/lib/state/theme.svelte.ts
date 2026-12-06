/**
 * Appearance: follow the system, light, dark, or "Nacht" (night): bands of
 * different greys, the work area a grey surface with black grid dots.
 */
import { store } from '../platform';

export type ThemeChoice = 'system' | 'light' | 'dark' | 'night';
export const THEMES: ThemeChoice[] = ['system', 'light', 'dark', 'night'];

class Theme {
  choice = $state<ThemeChoice>(store.get('theme', 'system'));

  constructor() {
    this.apply();
  }

  set(c: ThemeChoice) {
    this.choice = c;
    store.set('theme', c);
    this.apply();
  }

  private apply() {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    if (this.choice === 'system') delete root.dataset.theme;
    else root.dataset.theme = this.choice;
  }
}

export const theme = new Theme();
