<script lang="ts">
  /** Dropdown of the last Leinwand views (long click on the Leinwand button). */
  import { fly } from 'svelte/transition';
  import { leinwandRecent } from '../state/leinwand-recent.svelte';
  import { app } from '../state/app.svelte';
  import Icon from './Icon.svelte';
  import { t, tn, loc } from '../i18n/index.svelte';

  const m = $derived(leinwandRecent.menu);
  const current = $derived(app.currentProject ? 'project:' + app.currentProject.id : app.cwd);

  function when(at: number) {
    return new Date(at).toLocaleString(loc(), { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
  }
</script>

<svelte:window
  onpointerdown={(e) => m && !(e.target as HTMLElement).closest('.recent-lw, [data-recent-lw]') && (leinwandRecent.menu = null)}
  onkeydown={(e) => m && e.key === 'Escape' && (leinwandRecent.menu = null)}
/>

{#if m}
  <div class="recent-lw" style:left="{m.x}px" style:top="{m.y}px" role="menu" transition:fly={{ y: -6, duration: 120 }}>
    <h4>{t('leinwand.recent')}</h4>
    {#each leinwandRecent.list as v (v.key)}
      <div class="row">
        <button class="item" class:on={v.key === current && app.view === 'leinwand'} role="menuitem" title={v.path ?? v.label} onclick={() => leinwandRecent.open(v)}>
          <Icon name={v.project ? 'kanban' : 'tree'} size={14} />
          <span class="name">{v.label}</span>
          <span class="meta">{tn('leinwand.windows', v.wins)} · {when(v.at)}</span>
        </button>
        <button class="x" title={t('leinwand.forget')} onclick={() => leinwandRecent.forget(v.key)}><Icon name="x" size={11} /></button>
      </div>
    {:else}
      <p>{t('leinwand.noRecent')}</p>
    {/each}
  </div>
{/if}

<style>
  .recent-lw {
    position: fixed;
    z-index: 85;
    width: 330px;
    max-height: 60vh;
    overflow-y: auto;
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
  .row {
    display: flex;
    align-items: center;
  }
  .item {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 8px;
    border-radius: 7px;
    text-align: left;
    color: var(--fg);
  }
  .item:hover {
    background: var(--bg-sunken);
  }
  .item.on {
    color: var(--accent);
    font-weight: 600;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13.5px;
  }
  .meta {
    flex: none;
    font-size: 11px;
    font-weight: 400;
    color: var(--fg-faint);
  }
  .x {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    color: var(--fg-faint);
    opacity: 0;
  }
  .row:hover .x {
    opacity: 1;
  }
  .x:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  p {
    margin: 6px 8px 8px;
    color: var(--fg-faint);
    font-size: 12px;
  }
</style>
