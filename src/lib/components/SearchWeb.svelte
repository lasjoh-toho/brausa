<script lang="ts">
  /**
   * Under the search field, after Return with words typed: search engines (arrows and
   * Return open the search in a new web tab), and with Return again the history filtered
   * by the words (more words narrow it, arrows and Return open a page).
   */
  import { app } from '../state/app.svelte';
  import { web } from '../state/web.svelte';
  import { i18n, t } from '../i18n/index.svelte';
  import { ENGINES, historyMatches } from '../core/websearch';
  import Icon from './Icon.svelte';

  let { mode, pick = $bindable(-1), onpicked }: { mode: 'engines' | 'history'; pick?: number; onpicked: (next?: 'history') => void } = $props();

  const query = $derived(app.search.trim());
  const pages = $derived(mode === 'history' ? historyMatches(Object.values(web.libraries).map((l) => l.history), query) : []);
  let list: HTMLElement | undefined = $state();

  /** Rows the arrows move through. */
  export function count(): number {
    return mode === 'engines' ? ENGINES.length + 1 : pages.length;
  }

  /** Return: the row picked (or, in the engines, the history when nothing is picked). Returns false when nothing happened. */
  export function enter(): boolean {
    if (mode === 'engines') {
      if (pick < 0 || pick === ENGINES.length) return false;
      open(ENGINES[pick].url(query, i18n.lang));
      return true;
    }
    const p = pages[pick < 0 ? 0 : pick];
    if (!p) return true;
    open(p.url);
    return true;
  }

  function open(url: string) {
    web.newTab(url);
    onpicked();
  }

  $effect(() => {
    void pick;
    list?.querySelector('.on')?.scrollIntoView({ block: 'nearest' });
  });
</script>

<div class="search-web" role="listbox" bind:this={list}>
  {#if mode === 'engines'}
    {#each ENGINES as e, i (e.id)}
      <button class="row" class:on={pick === i} role="option" aria-selected={pick === i} onpointerdown={(ev) => ev.preventDefault()} onclick={() => open(e.url(query, i18n.lang))} onpointerenter={() => (pick = i)}>
        <Icon name="globe" size={13} />
        <span class="what">{query}</span>
        <span class="where">{e.name}</span>
      </button>
    {/each}
    <button class="row hist" class:on={pick === ENGINES.length} role="option" aria-selected={pick === ENGINES.length} onpointerdown={(ev) => ev.preventDefault()} onclick={() => ((pick = -1), onpicked('history'))} onpointerenter={() => (pick = ENGINES.length)}>
      <Icon name="clock" size={13} />
      <span class="what">{query}</span>
      <span class="where">{t('toolbar.webHistory')}</span>
    </button>
  {:else}
    {#each pages as p, i (p.url)}
      <button class="row" class:on={pick === i} role="option" aria-selected={pick === i} title={p.url} onpointerdown={(ev) => ev.preventDefault()} onclick={() => open(p.url)} onpointerenter={() => (pick = i)}>
        <Icon name="clock" size={13} />
        <span class="what">{p.title || p.url}</span>
        <span class="where">{p.url.replace(/^https?:\/\/(www\.)?/, '').split('/')[0]}</span>
      </button>
    {:else}
      <p class="none">{t('toolbar.webHistoryNone')}</p>
    {/each}
  {/if}
</div>

<style>
  .search-web {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    right: 0;
    min-width: 320px;
    z-index: 90;
    max-height: 60vh;
    overflow: auto;
    padding: 4px;
    border-radius: 10px;
    background: var(--bg-elev);
    box-shadow:
      var(--shadow),
      0 0 0 1px var(--line);
    font-size: 13px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 7px;
    color: var(--fg-muted);
    text-align: left;
  }
  .row.on {
    background: var(--accent);
    color: #fff;
  }
  .row.hist {
    margin-top: 2px;
  }
  .what {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: inherit;
    font-weight: 500;
  }
  .row:not(.on) .what {
    color: var(--fg);
  }
  .where {
    flex: none;
    font-size: 11.5px;
    opacity: 0.75;
  }
  .none {
    margin: 6px 8px;
    color: var(--fg-faint);
  }
</style>
