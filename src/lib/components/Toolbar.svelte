<script lang="ts">
  import { panels } from '../state/panels.svelte';
  import CoverExit from './CoverExit.svelte';
  import AppGlyph from './AppGlyph.svelte';
  import SearchWeb from './SearchWeb.svelte';
  import { launcher } from '../state/launcher.svelte';
  import { updates } from '../state/updates.svelte';
  import { app } from '../state/app.svelte';
  import { drag } from '../state/drag.svelte';
  import { crumbs, relativeTo } from '../core/paths';
  import { formatRange } from '../core/dates';
  import { SORT_KEYS, type ViewMode } from '../core/views';
  import { modLabel } from '../platform';
  import Icon from './Icon.svelte';
  import { CATEGORIES } from '../core/format';
  import { web } from '../state/web.svelte';
  import { board } from '../state/board.svelte';
  import { t } from '../i18n/index.svelte';
  import { leinwandRecent } from '../state/leinwand-recent.svelte';

  /** Web or Machine: shows that side of the sidebar (opening it); clicking the side shown closes it. */
  function side(which: 'web' | 'machine') {
    if (app.sidebarOpen && web.side === which) return app.toggleSidebar();
    web.setSide(which);
    if (!app.sidebarOpen) app.toggleSidebar();
  }
  import RecentLeinwand from './RecentLeinwand.svelte';

  let { accent = null }: { accent?: { color: string; light: boolean } | null } = $props();

  const path = $derived(crumbs(app.cwd, app.home));
  const typeLabel = $derived(
    !app.typeFilter ? t('toolbar.allTypes') : app.typeFilter === 'medien' ? t('toolbar.media') : (CATEGORIES.find((c) => c.key === app.typeFilter)?.label ?? app.typeFilter)
  );
  const allViews: { id: ViewMode; icon: string }[] = [
    { id: 'start', icon: 'home' },
    { id: 'stream', icon: 'grid' },
    { id: 'panes', icon: 'columns' },
    { id: 'table', icon: 'table' },
    { id: 'leinwand', icon: 'tree' },
    { id: 'kanban', icon: 'kanban' },
    { id: 'timeline', icon: 'timeline' },
    { id: 'calendar', icon: 'calendar' },
    { id: 'map', icon: 'map' },
    { id: 'board', icon: 'nodes' }
  ];
  // The start page is a project's.
  // Start page and map belong to projects.
  const views = $derived(allViews.filter((v) => (v.id !== 'start' && v.id !== 'board') || app.project));

  // Sort menu: picking the current key again reverses the order.
  let sortMenu = $state<{ x: number; y: number } | null>(null);
  function openSort(e: MouseEvent) {
    if (sortMenu) return void (sortMenu = null);
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    sortMenu = { x: r.left, y: r.bottom + 4 };
  }
  function outside(e: PointerEvent) {
    if (sortMenu && !(e.target as HTMLElement).closest('.sort-menu, .sort-btn')) sortMenu = null;
  }

  /** A long click (or right click) on the Leinwand button: the last Leinwand views drop down below the bar. */
  let pressTimer: ReturnType<typeof setTimeout> | null = null;
  let longPressed = false;
  function showRecent(el: HTMLElement) {
    const r = el.getBoundingClientRect();
    leinwandRecent.menu = { x: Math.max(8, Math.min(r.left - 140, window.innerWidth - 340)), y: r.bottom + 8 };
  }
  function pressDown(e: PointerEvent, id: ViewMode) {
    longPressed = false;
    if (id !== 'leinwand' || e.button !== 0) return;
    const el = e.currentTarget as HTMLElement;
    pressTimer = setTimeout(() => {
      longPressed = true;
      showRecent(el);
    }, 450);
  }
  function pressEnd() {
    if (pressTimer) clearTimeout(pressTimer);
    pressTimer = null;
  }
  function pickView(id: ViewMode) {
    if (longPressed) return void (longPressed = false);
    app.setView(id);
  }

  let searchEl: HTMLInputElement;
  /** ⌘F or its button: an empty search field, ready to type. */
  export function focusSearch() {
    app.search = '';
    searchEl?.focus();
  }

  /** Under the search field after Return: search engines, then (Return again) the history. */
  let webMenu = $state<'engines' | 'history' | null>(null);
  let webPick = $state(-1);
  let searchWeb: SearchWeb | undefined = $state();
  $effect(() => {
    web.searchMenu = webMenu !== null;
  });
  // Typing more words starts the history list from its top again.
  $effect(() => {
    void app.search;
    if (webMenu === 'history') webPick = -1;
  });

  function onSearchKey(e: KeyboardEvent) {
    if (app.searchMode === 'filter' && webMenu && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault();
      const n = searchWeb?.count() ?? 0;
      if (n) webPick = e.key === 'ArrowDown' ? Math.min(n - 1, webPick + 1) : Math.max(webMenu === 'engines' ? -1 : 0, webPick - 1);
      return;
    }
    if (e.key === 'Enter' && app.searchMode === 'filter' && app.search.trim()) {
      e.preventDefault();
      if (!webMenu) return void ((webMenu = 'engines'), (webPick = -1));
      if (!searchWeb?.enter()) {
        webMenu = 'history';
        webPick = -1;
      }
      return;
    }
    if (e.key === 'Escape' && webMenu) {
      webMenu = null;
      return;
    }
    if (e.key === 'Enter' && app.searchMode === 'select') {
      const n = app.selectPattern(app.search);
      app.toast(t('toolbar.selected', { n }));
    } else if (e.key === 'Escape') {
      app.search = '';
      searchEl.blur();
    }
  }

  // Little room: the toolbar's buttons show only their icons (the labels stay as tooltips).
  let compact = $state(false);
  function fit(node: HTMLElement) {
    let need = 0;
    const check = () => {
      if (!compact && node.scrollWidth > node.clientWidth + 1) {
        need = node.scrollWidth;
        compact = true;
      } else if (compact && node.clientWidth >= need) compact = false;
    };
    const ro = new ResizeObserver(check);
    ro.observe(node);
    return { destroy: () => ro.disconnect() };
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(ev) => sortMenu && ev.key === 'Escape' && (sortMenu = null)} />

<RecentLeinwand />

{#if sortMenu}
  <div class="sort-menu" style:left="{sortMenu.x}px" style:top="{sortMenu.y}px" role="menu">
    {#each SORT_KEYS as k (k.key)}
      <button class:on={app.sort === k.key} role="menuitemradio" aria-checked={app.sort === k.key} onclick={() => app.setSort(k.key)}>
        <span>{k.label}</span>
        {#if app.sort === k.key}<Icon name={app.desc ? 'sortDown' : 'sortUp'} size={13} />{/if}
      </button>
    {/each}
    <p>{t('toolbar.sortAgain')}</p>
  </div>
{/if}

<header data-tauri-drag-region class="toolbar" class:compact use:fit class:bare={!app.sidebarOpen} class:over={!!app.preview} class:light={accent?.light && app.previewUnderBar} style:--tint={accent?.color}>
  <!-- Above the sidebar: the menu button, the name and the settings. -->
  <div class="brand" data-tauri-drag-region>
    <button class="gear" onclick={() => app.toggleSidebar()} title={app.sidebarOpen ? t('sidebar.hide') : t('toolbar.showSidebar')} aria-label={app.sidebarOpen ? t('sidebar.hide') : t('toolbar.showSidebar')}><Icon name="menu" size={15} /></button>
    <!-- The sidebar's two sides share one place: the web (tabs, workspaces) and the machine (places, folders). -->
    <span class="sides" role="tablist" title={t('webpane.side.title')}>
      <button role="tab" class:on={app.sidebarOpen && web.side === 'machine'} aria-selected={web.side === 'machine'} onclick={() => side('machine')}>{t('webpane.side.machine')}</button>
      <button role="tab" class:on={app.sidebarOpen && web.side === 'web'} aria-selected={web.side === 'web'} onclick={() => side('web')}>{t('webpane.side.web')}</button>
    </span>
    {#if app.backend.name === 'demo'}<span class="demo" title={t('sidebar.demoHint')}>Demo</span>{/if}
    <span class="grow" data-tauri-drag-region></span>
    <button class="gear" class:on={app.sidebarOpen && web.side === 'settings'} class:dot={!!updates.available} title={t('settings.title')} aria-label={t('settings.title')} aria-pressed={app.sidebarOpen && web.side === 'settings'} onclick={() => web.toggleSettings()}>
      <Icon name="gear" size={14} />
    </button>
  </div>
  <div class="nav">
    <button class="btn icon" onclick={() => app.back()} disabled={!app.history.length} title={t('toolbar.back')}>
      <Icon name="back" />
    </button>
    <button class="btn icon" onclick={() => app.forward()} disabled={!app.future.length} title={t('toolbar.forward')}>
      <Icon name="forward" />
    </button>
  </div>

  <nav class="crumbs" aria-label={t('toolbar.path')}>
    {#if app.currentProject}
      <span class="crumb last proj" title={t('toolbar.projectHint')}>
        <Icon name="kanban" size={13} />
        {app.currentProject.name}
      </span>
    {/if}
    {#each app.currentProject ? [] : path as c, i (c.path)}
      {#if i > 0}<span class="sep">/</span>{/if}
      <button
        class="crumb"
        class:last={i === path.length - 1}
        class:hit={drag.active && drag.hit?.kind === 'crumb' && drag.hit.path === c.path}
        data-drop="crumb"
        data-path={c.path}
        onclick={() => app.navigate(c.path)}>{c.name.replace(/!$/, '')}</button
      >
    {/each}
    {#if app.funnel}
      <span class="chip funnel">
        <Icon name="filter" size={11} />
        {relativeTo(app.funnel, app.cwd)}
        <button onclick={() => app.setFunnel(null)} aria-label={t('toolbar.removeFilter')}><Icon name="x" size={11} /></button>
      </span>
    {/if}
    {#if app.dateFilter && app.view !== 'calendar'}
      <span class="chip funnel">
        <Icon name="calendar" size={11} />
        {formatRange(app.dateFilter)}
        <button onclick={() => app.setDateFilter(null)} aria-label={t('toolbar.removeDateFilter')}><Icon name="x" size={11} /></button>
      </span>
    {/if}
  </nav>

  <div class="search" class:select={app.searchMode === 'select'}>
    <button
      class="mode"
      title={app.searchMode === 'filter' ? t('toolbar.modeFilter') : t('toolbar.modeSelect')}
      onclick={() => (app.searchMode = app.searchMode === 'filter' ? 'select' : 'filter')}
    >
      <Icon name={app.searchMode === 'filter' ? 'search' : 'select'} size={14} />
    </button>
    <input
      bind:this={searchEl}
      bind:value={app.search}
      onkeydown={onSearchKey}
      onblur={() => (webMenu = null)}
      placeholder={app.searchMode === 'select' ? t('toolbar.selectPlaceholder') : app.contentSearch ? t('toolbar.docsPlaceholder') : t('toolbar.searchPlaceholder')}
      spellcheck="false"
    />
    <button class="kbd" onclick={focusSearch} title={t('toolbar.clearSearch')} aria-label={t('toolbar.clearSearch')}>{modLabel}F</button>
    {#if webMenu && app.search.trim()}
      <SearchWeb bind:this={searchWeb} bind:pick={webPick} mode={webMenu} onpicked={(next) => (webMenu = next ?? null)} />
    {/if}
  </div>

  <CoverExit />

  <button class="btn icon apps-btn" class:on={launcher.open} onclick={() => launcher.toggle()} title={t('launcher.toggle')} aria-label={t('apps.title')}>
    <AppGlyph size={18} />
  </button>

  <div class="seg" role="tablist">
    {#each views as v (v.id)}
      <button
        class="btn"
        class:on={app.view === v.id}
        onclick={() => pickView(v.id)}
        onpointerdown={(e) => pressDown(e, v.id)}
        onpointerup={pressEnd}
        onpointerleave={pressEnd}
        oncontextmenu={(e) => v.id === 'leinwand' && (e.preventDefault(), showRecent(e.currentTarget as HTMLElement))}
        data-recent-lw={v.id === 'leinwand' ? '' : undefined}
        title={v.id === 'leinwand' ? t('toolbar.view.leinwand') + '\n' + t('leinwand.recentHint') : t(`toolbar.view.${v.id}`)}
        role="tab"
        aria-selected={app.view === v.id}
      >
        <Icon name={v.icon} size={18} />
      </button>
    {/each}
  </div>

  {#if app.view === 'kanban'}
    <div class="seg">
      <button class="btn" class:on={app.kanbanBy === 'tag'} onclick={() => app.setKanbanBy('tag')}>{t('toolbar.byTag')}</button>
      <button class="btn" class:on={app.kanbanBy === 'subfolder'} onclick={() => app.setKanbanBy('subfolder')}>{t('toolbar.bySubfolder')}</button>
    </div>
  {/if}

  {#if app.view !== 'board' && app.view !== 'start'}
    <div class="seg mode" role="radiogroup" aria-label={t('toolbar.mode')}>
      <button class="btn" class:on={!app.recursive} role="radio" aria-checked={!app.recursive} onclick={() => app.recursive && app.setRecursive(false)} title={t('toolbar.modeFolderHint')}>
        <Icon name="folder" size={17} /><span class="lbl">{t('toolbar.modeFolder')}</span>
      </button>
      <button class="btn" class:on={app.recursive} role="radio" aria-checked={app.recursive} onclick={() => !app.recursive && app.setRecursive(true)} title={t('toolbar.streamHint')}>
        <Icon name="stream" size={17} /><span class="lbl">{t('toolbar.modeFlat')}</span>
      </button>
    </div>
    <label class="btn types" class:on={!!app.typeFilter || (app.showSystem && app.systemAllowed) || app.contentSearch || app.noDupes} title={t('toolbar.typeHint')}>
      <span class="icon-only"><Icon name={app.contentSearch ? 'search' : 'filter'} size={13} /></span>
      {#if app.contentSearch}
        <span class="lbl two">{t('toolbar.searchIn')}<br />{t('toolbar.inDocuments')}{app.typeFilter ? ` · ${typeLabel}` : ''}</span>
      {:else}
        <span class="lbl">{typeLabel}{app.showSystem && app.systemAllowed ? ' + ' + t('toolbar.system') : ''}{app.noDupes ? ' · ' + t('toolbar.noDupesShort') : ''}</span>
      {/if}
      <select
        value={app.typeFilter ?? ''}
        onchange={(ev) => {
          const v = ev.currentTarget.value;
          if (v === '__system') {
            ev.currentTarget.value = app.typeFilter ?? '';
            app.setShowSystem(!app.showSystem);
          } else if (v === '__nodupes') {
            ev.currentTarget.value = app.typeFilter ?? '';
            app.setNoDupes(!app.noDupes);
          } else if (v === '__content') {
            ev.currentTarget.value = app.typeFilter ?? '';
            app.setContentSearch(!app.contentSearch);
          } else app.setTypeFilter(v || null);
        }}
      >
        <option value="">{t('toolbar.allTypes')}</option>
        <option value="medien">{t('toolbar.media')}</option>
        {#each CATEGORIES as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
        <option disabled>──────</option>
        <option value="__nodupes">{app.noDupes ? '✓ ' : ''}{t('toolbar.noDupes')}</option>
        <option value="__content">{app.contentSearch ? '✓ ' : ''}{t('toolbar.searchDocs')}</option>
        {#if app.systemAllowed}
          <option value="__system">{app.showSystem ? '✓ ' : ''}{t('toolbar.showSystem')}</option>
        {/if}
      </select>
      <Icon name="chevronDown" size={12} />
    </label>

    <div class="sortbox">
      <button class="btn types sort-btn" class:on={!!sortMenu} title={t('toolbar.sortBy')} onclick={openSort}>
        <span class="lbl">{SORT_KEYS.find((k) => k.key === app.sort)?.label ?? 'Name'}</span>
        <Icon name="chevronDown" size={12} />
      </button>
      <button
        class="btn icon"
        onclick={() => app.setSort(app.sort, !app.desc)}
        title={app.desc ? t('toolbar.descending') : t('toolbar.ascending')}
        aria-label={t('toolbar.sortDirection')}><Icon name={app.desc ? 'sortDown' : 'sortUp'} size={14} /></button
      >
    </div>

    {#if app.view !== 'panes' && app.view !== 'table'}
    <input
      class="zoom"
      type="range"
      min="96"
      max="360"
      step="4"
      value={app.tileSize}
      oninput={(e) => app.setTileSize(Number(e.currentTarget.value))}
      onwheel={(e) => {
        e.preventDefault();
        app.zoomTiles(e.deltaY);
      }}
      title={t('toolbar.zoomHint')}
      aria-label={t('toolbar.tileSize')}
    />
    {/if}
  {/if}

  <button
    class="btn icon"
    class:on={web.open}
    onclick={() => web.openBrowser()}
    oncontextmenu={(e) => panels.showMenu('web', e, () => web.openBrowser())}
    title={t('toolbar.webHint')}
    aria-label={t('toolbar.web')}
  >
    <Icon name="globe" size={15} />
  </button>
  <button
    class="btn icon"
    class:on={app.view === 'board' ? board.panelOpen : !!app.pane}
    onclick={() => (app.view === 'board' ? board.togglePanel() : app.setPane(app.pane ? null : app.cwd))}
    oncontextmenu={(e) => (app.view === 'board' ? panels.showMenu('files', e, () => board.togglePanel(true)) : panels.showMenu('side', e, () => app.setPane(app.pane ?? app.cwd)))}
    title={app.view === 'board' ? t('toolbar.projectFiles') : t('toolbar.paneHint')}
    aria-label={t('toolbar.pane')}
  >
    <Icon name="split" size={15} />
  </button>
  <button
    class="btn icon drop-trigger"
    class:on={app.zonesOpen}
    class:hot={drag.active}
    class:hit={drag.hit?.kind === 'grid-trigger'}
    data-drop="grid-trigger"
    onclick={() => app.toggleZones()}
    title={t('toolbar.dropHint')}
    aria-label={t('toolbar.drop')}
  >
    <Icon name="dropIn" size={16} />
  </button>
  <button class="btn icon" class:on={!!app.tagSource} onclick={() => app.openTags()} title={t('toolbar.tagHint')} aria-label={t('toolbar.tags')}>
    <Icon name="tag" size={15} />
  </button>
</header>

<style>
  .proj {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sortbox {
    display: flex;
    align-items: center;
  }
  .types {
    position: relative;
    cursor: pointer;
  }
  /* The select is invisible over its label, so the button is only as wide as the chosen option. */
  .types select {
    position: absolute;
    inset: 0;
    width: 100%;
    opacity: 0;
    cursor: pointer;
  }
  .types select option {
    color: initial;
  }
  .toolbar .icon-only {
    display: none;
  }
  .lbl.two {
    font-size: 11px;
    line-height: 1.1;
    text-align: left;
  }
  .toolbar.compact .lbl {
    display: none;
  }
  .toolbar.compact .icon-only {
    display: inline-flex;
  }
  .toolbar {
    position: relative;
    z-index: 30;
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--toolbar-h);
    padding: 0 8px;
    border-bottom: 1px solid var(--line);
    background: var(--band-bar);
    transition:
      background 0.35s,
      border-color 0.35s,
      color 0.35s;
  }
  /* While previewing, the toolbar sits on the dark preview; once the picture is zoomed under it,
     the preview lays tinted glass under the whole top row (see Preview). */
  .toolbar.over {
    background: transparent;
    border-color: transparent;
    color: #fff;
  }
  .toolbar.over :global(.btn),
  .toolbar.over .crumb,
  .toolbar.over .sep {
    color: rgba(255, 255, 255, 0.85);
  }
  .toolbar.over .search,
  .toolbar.over .seg {
    background: rgba(255, 255, 255, 0.14);
  }
  .toolbar.over :global(.btn.on) {
    background: rgba(255, 255, 255, 0.22);
    box-shadow: none;
  }
  .toolbar.over.light :global(.btn.on) {
    background: rgba(0, 0, 0, 0.1);
  }
  .toolbar.over.light {
    color: #111;
  }
  .toolbar.over.light :global(.btn),
  .toolbar.over.light .crumb,
  .toolbar.over.light .sep {
    color: rgba(0, 0, 0, 0.72);
  }
  .toolbar.over.light .search,
  .toolbar.over.light .seg {
    background: rgba(0, 0, 0, 0.08);
  }
  .nav {
    display: flex;
  }
  .icon {
    padding: 0 6px;
  }
  .crumbs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 2px;
    overflow: hidden;
  }
  .crumb {
    padding: 4px 6px;
    border-radius: 6px;
    color: var(--fg-muted);
    white-space: nowrap;
  }
  .crumb:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .crumb.last {
    color: var(--fg);
    font-weight: 600;
  }
  .crumb.hit {
    background: var(--accent);
    color: #fff;
  }
  .sep {
    color: var(--fg-faint);
  }
  .funnel {
    margin-left: 6px;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .funnel button {
    display: grid;
    color: inherit;
  }
  /* Stands out from the bar: a light field with a frame (dark in dark modes). */
  .search {
    position: relative;
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 0 1 260px;
    min-width: 150px;
    height: 30px;
    padding: 0 4px 0 8px;
    border-radius: 8px;
    background: var(--bg);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--fg) 22%, transparent),
      inset 0 1px 2px rgba(0, 0, 0, 0.08);
    transition: box-shadow 0.15s;
  }
  .search:focus-within {
    box-shadow:
      inset 0 0 0 1.5px var(--accent),
      0 0 0 3px var(--accent-soft);
  }
  .search .kbd {
    font-family: var(--mono);
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--line);
    color: var(--fg-muted);
    background: var(--bg-sunken);
    cursor: pointer;
  }
  .search .kbd:hover {
    color: var(--fg);
    border-color: var(--fg-muted);
  }
  .search.select {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
  }
  .search .mode {
    display: grid;
    color: var(--fg-muted);
  }
  .search.select .mode {
    color: var(--accent);
  }
  .zoom {
    width: 80px;
    accent-color: var(--fg-muted);
  }
  .sort-menu {
    position: fixed;
    z-index: 80;
    min-width: 170px;
    padding: 5px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: var(--bg-elev);
    box-shadow: var(--shadow);
  }
  .sort-menu button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 5px 8px;
    border-radius: 6px;
    font-size: 13px;
    color: var(--fg);
  }
  .sort-menu button:hover {
    background: var(--bg-sunken);
  }
  .sort-menu button.on {
    font-weight: 600;
    color: var(--accent);
  }
  .sort-menu p {
    margin: 4px 8px 2px;
    font-size: 11px;
    color: var(--fg-faint);
  }
  .mode .btn {
    gap: 5px;
  }
  /* macOS: without the sidebar the window buttons sit over the toolbar. */
  .brand {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
    height: 100%;
    margin-left: -8px;
    padding: 0 6px 0 8px;
    font-weight: 650;
    letter-spacing: -0.02em;
    font-size: 15px;
  }
  .sides {
    display: inline-flex;
    gap: 1px;
    margin-left: 4px;
    padding: 2px;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .sides button {
    padding: 2px 9px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-faint);
  }
  .sides button.on {
    background: var(--bg-elev);
    color: var(--fg);
    box-shadow: 0 0 0 1px var(--line);
  }
  .gear {
    position: relative;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .gear:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .gear.on {
    background: var(--bg-elev);
    color: var(--fg);
    box-shadow: 0 0 0 1px var(--line);
  }
  .gear.dot::after {
    content: '';
    position: absolute;
    top: 3px;
    right: 3px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
  .demo {
    margin-left: 8px;
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-faint);
    background: var(--bg-sunken);
  }
  .drop-trigger.hot {
    color: var(--accent);
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .drop-trigger.hit {
    background: var(--accent);
    color: #fff;
  }
  .apps-btn {
    padding: 0 4px;
  }
  .apps-btn.on {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
</style>
