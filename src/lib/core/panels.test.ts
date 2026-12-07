import { describe, expect, it } from 'vitest';
import { nextPanels } from './panels';

describe('nextPanels', () => {
  it('closes the other panels: the Finder and one panel at most', () => {
    expect(nextPanels(['side'], 'web', null)).toEqual({ close: ['side'], instead: null });
    expect(nextPanels(['notes', 'files'], 'stories', null)).toEqual({ close: ['notes', 'files'], instead: null });
  });

  it('keeps a panel standing in place of the Finder, so two panels share the window', () => {
    const instead = { id: 'side' as const, side: 'left' as const };
    expect(nextPanels(['side'], 'web', instead)).toEqual({ close: [], instead });
    expect(nextPanels(['side', 'web'], 'notes', instead)).toEqual({ close: ['web'], instead });
  });

  it('forgets a place in front of the Finder whose panel is closed', () => {
    expect(nextPanels([], 'web', { id: 'side', side: 'right' })).toEqual({ close: [], instead: null });
  });

  it('a panel opening in place of the Finder keeps one other panel beside it', () => {
    const instead = { id: 'web' as const, side: 'right' as const };
    expect(nextPanels(['side'], 'web', instead)).toEqual({ close: [], instead });
    expect(nextPanels(['files', 'notes'], 'web', instead)).toEqual({ close: ['notes'], instead });
  });
});
