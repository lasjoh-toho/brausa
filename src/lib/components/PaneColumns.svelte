<script lang="ts">
  /**
   * The layers of the column view: a folder clicked in the list opens as a column
   * to its right, a folder in that column opens the next one, and so on, with the
   * preview at the end. "Als Leinwand öffnen" turns the chain into Leinwand
   * windows joined by lines (the same folders, opened from each other).
   */
  import { untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import type { Entry } from '../core/types';
  import { app } from '../state/app.svelte';
  import { drag } from '../state/drag.svelte';
  import { basename } from '../core/paths';
  import { family } from '../core/format';
  import { isToggleKey, store } from '../platform';
  import { chainToWins } from '../core/leinwand';
  import Icon from './Icon.svelte';
  import { t, loc } from '../i18n/index.svelte';

  /** The folders opened as columns, each inside the one before (the first inside the current folder). */
  let chain = $state<string[]>([]);
  const lists = new SvelteMap<string, Entry[]>();

  // A single folder picked in the list opens the first column; anything else in the list closes them.
  $effect(() => {
    const sel = [...app.selection];
    const inList = sel.length === 1 ? app.visible.find((e) => e.path === sel[0]) : undefined;
    untrack(() => {
      if (inList?.kind === 'dir') {
        if (chain[0] !== inList.path) chain = [inList.path];
      } else if (sel.length && sel.every((p) => app.visible.some((e) => e.path === p))) chain = [];
    });
  });
  // Another folder: start over.
  $effect(() => {
    void app.cwd;
    untrack(() => (chain = []));
  });

  $effect(() => {
    void app.fsVersion;
    const want = chain;
    untrack(() => {
      for (const p of [...lists.keys()]) if (!want.includes(p)) lists.delete(p);
    });
    for (const p of want)
      app.backend
        .listDir(p, { includeHidden: app.showSystem && app.systemAllowed })
        .then((es) => lists.set(p, [...es].sort((a, b) => (a.kind === b.kind ? a.name.localeCompare(b.name, loc(), { numeric: true }) : a.kind === 'dir' ? -1 : 1))))
        .catch(() => (chain = chain.slice(0, chain.indexOf(p))));
  });

  // Selection, preview and context menu know the files of the columns.
  $effect(() => {
    app.shownElsewhere = [...lists.values()].flat();
    return () => (app.shownElsewhere = []);
  });

  function click(ev: PointerEvent, e: Entry, col: number) {
    if (ev.shiftKey || isToggleKey(ev)) return app.select(e.path, 'toggle');
    app.select(e.path, 'replace');
    chain = e.kind === 'dir' ? [...chain.slice(0, col + 1), e.path] : chain.slice(0, col + 1);
  }

  function itemsFor(e: Entry): Entry[] {
    return app.selection.has(e.path) ? app.selectedEntries : [e];
  }

  /** The chain as Leinwand windows of the current folder, then switch to the Leinwand. */
  function toLeinwand() {
    const all = store.get<Record<string, { wins: { path: string; parent: string | null }[]; mode?: string; moved?: Record<string, unknown> }>>('leinwand', {});
    const prev = all[app.cwd];
    all[app.cwd] = { ...prev, wins: chainToWins(app.cwd, chain, prev?.wins), mode: prev?.mode ?? 'right', moved: prev?.moved ?? {} };
    store.set('leinwand', all);
    app.setView('leinwand');
  }

  let scroller = $state<HTMLElement>();
  // The newest column scrolls into view.
  $effect(() => {
    void chain.length;
    requestAnimationFrame(() => scroller && (scroller.scrollLeft = scroller.scrollWidth));
  });
</script>

{#if chain.length}
  <div class="cols" bind:this={scroller} data-autoscroll>
    {#each chain as dir, i (dir)}
      {@const list = lists.get(dir) ?? []}
      {@const colHit = drag.active && drag.hit?.kind === 'folder' && drag.hit.path === dir}
      <div class="col" class:hit={colHit} data-drop="folder" data-path={dir}>
        <div class="head">
          <Icon name="folder" size={13} />
          <span class="name" title={dir}>{basename(dir)}</span>
          <span class="n">{list.length}</span>
        </div>
        <div class="rows" role="listbox" aria-multiselectable="true">
          {#each list as e (e.path)}
            {@const open = chain[i + 1] === e.path}
            {@const rowHit = e.kind === 'dir' && drag.active && drag.hit?.kind === 'folder' && drag.hit.path === e.path}
            <div
              class="row"
              class:sel={app.selection.has(e.path)}
              class:open
              class:hit={rowHit}
              role="option"
              aria-selected={app.selection.has(e.path)}
              tabindex="-1"
              title={e.path}
              data-path={e.path}
              data-drop={e.kind === 'dir' ? 'folder' : undefined}
              onpointerdown={(ev) => drag.begin(ev, () => itemsFor(e), 'pane', (up) => click(up, e, i))}
              ondblclick={() => (e.kind === 'dir' ? app.navigate(e.path) : app.open(e))}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                ev.stopPropagation();
                if (!app.selection.has(e.path)) app.select(e.path, 'replace');
                app.menu = { x: ev.clientX, y: ev.clientY, entry: e };
              }}
            >
              <Icon name={e.kind === 'dir' ? 'folder' : family(e.ext) === 'image' ? 'image' : 'file'} size={14} />
              <span class="name">{e.name}</span>
              {#if e.kind === 'dir'}<Icon name="chevron" size={11} />{/if}
            </div>
          {:else}
            <div class="none">{t('leinwand.empty')}</div>
          {/each}
        </div>
      </div>
    {/each}
    {#if !app.project}<button class="to-lw" title={t('leinwand.fromPanesHint')} onclick={toLeinwand}><Icon name="tree" size={15} />{t('leinwand.fromPanes')}</button>{/if}
  </div>
{/if}

<style>
  .cols {
    position: relative;
    flex: 0 1 auto;
    display: flex;
    min-width: 240px;
    min-height: 0;
    overflow-x: auto;
    border-left: 1px solid var(--line);
  }
  .col {
    flex: none;
    display: flex;
    flex-direction: column;
    width: 230px;
    min-height: 0;
    border-right: 1px solid var(--line);
    background: var(--bg);
  }
  .col.hit {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border-bottom: 1px solid var(--line);
    font-weight: 600;
    color: var(--fg-muted);
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    white-space: nowrap;
  }
  .row :global(svg) {
    flex: none;
    color: var(--fg-faint);
  }
  .row:hover {
    background: var(--bg-sunken);
  }
  .row.open {
    background: color-mix(in srgb, var(--accent-soft) 70%, var(--bg-sunken));
  }
  .row.sel {
    background: var(--accent);
    color: #fff;
  }
  .row.sel :global(svg) {
    color: #fff;
  }
  .row.hit {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .n {
    font-size: 11px;
    font-weight: 400;
    color: var(--fg-faint);
  }
  .none {
    padding: 8px 10px;
    color: var(--fg-faint);
  }
  .to-lw {
    position: sticky;
    right: 8px;
    bottom: 10px;
    align-self: flex-end;
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 8px 10px -4px;
    padding: 7px 12px;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-weight: 600;
    white-space: nowrap;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.2);
  }
</style>
