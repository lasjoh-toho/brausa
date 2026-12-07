<script lang="ts">
  /** Right click on a panel's button: open it in place of the Finder (left or right), or next to it. */
  import { fly } from 'svelte/transition';
  import { panels } from '../state/panels.svelte';
  import { t } from '../i18n/index.svelte';

  const m = $derived(panels.menu);
  const here = $derived(m && panels.instead?.id === m.id && panels.isOpen(m.id) ? panels.instead.side : null);
</script>

<svelte:window
  onpointerdown={(e) => m && !(e.target as HTMLElement).closest('.panel-place') && (panels.menu = null)}
  onkeydown={(e) => m && e.key === 'Escape' && (panels.menu = null)}
/>

{#if m}
  <div class="panel-place" style:left="{Math.min(m.x, innerWidth - 270)}px" style:top="{m.y + 6}px" role="menu" transition:fly={{ y: -6, duration: 120 }}>
    <h4>{t('panel.placeTitle')}</h4>
    <button role="menuitem" class:on={here === 'left'} onclick={() => panels.place(m.id, 'left', m.open)}>
      <svg viewBox="0 0 24 16" width="24" height="16" aria-hidden="true"><rect x="1" y="1" width="22" height="14" rx="2" class="frame" /><rect x="2.5" y="2.5" width="9" height="11" rx="1" class="fill" /></svg>
      {t('panel.insteadLeft')}
    </button>
    <button role="menuitem" class:on={here === 'right'} onclick={() => panels.place(m.id, 'right', m.open)}>
      <svg viewBox="0 0 24 16" width="24" height="16" aria-hidden="true"><rect x="1" y="1" width="22" height="14" rx="2" class="frame" /><rect x="12.5" y="2.5" width="9" height="11" rx="1" class="fill" /></svg>
      {t('panel.insteadRight')}
    </button>
    <button role="menuitem" class:on={!here && panels.isOpen(m.id)} onclick={() => panels.place(m.id, null, m.open)}>
      <svg viewBox="0 0 24 16" width="24" height="16" aria-hidden="true"><rect x="1" y="1" width="22" height="14" rx="2" class="frame" /><rect x="15.5" y="2.5" width="6" height="11" rx="1" class="fill" /></svg>
      {t('panel.beside')}
    </button>
    <p>{t('panel.insteadHint')}</p>
  </div>
{/if}

<style>
  .panel-place {
    position: fixed;
    z-index: 90;
    width: 260px;
    padding: 6px;
    border-radius: 11px;
    border: 1px solid var(--line);
    background: var(--bg-elev);
    box-shadow: var(--shadow);
  }
  h4 {
    margin: 4px 8px 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 7px 8px;
    border-radius: 7px;
    text-align: left;
    color: var(--fg);
  }
  button:hover {
    background: var(--bg-sunken);
  }
  button.on {
    color: var(--accent);
  }
  .frame {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    opacity: 0.6;
  }
  .fill {
    fill: currentColor;
    opacity: 0.55;
  }
  p {
    margin: 6px 8px 4px;
    font-size: 11px;
    line-height: 1.4;
    color: var(--fg-faint);
  }
</style>
