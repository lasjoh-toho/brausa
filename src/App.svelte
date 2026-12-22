<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from './lib/state/app.svelte';
  import { drag } from './lib/state/drag.svelte';
  import { isMac, isToggleKey } from './lib/platform';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Toolbar from './lib/components/Toolbar.svelte';
  import SidePane from './lib/components/SidePane.svelte';
  import WebPane from './lib/components/WebPane.svelte';
  import { web } from './lib/state/web.svelte';
  import Leinwand from './lib/components/Leinwand.svelte';
  import LauncherBar from './lib/components/LauncherBar.svelte';
  import Launcher from './lib/components/Launcher.svelte';
  import { launcher } from './lib/state/launcher.svelte';
  import Canvas from './lib/components/Canvas.svelte';
  import Tray from './lib/components/Tray.svelte';
  import DropBar from './lib/components/DropBar.svelte';
  import DropGrid from './lib/components/DropGrid.svelte';
  import DragGhost from './lib/components/DragGhost.svelte';
  import TagBar from './lib/components/TagBar.svelte';
  import Preview from './lib/components/Preview.svelte';
  import GridEditor from './lib/components/GridEditor.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import Busy from './lib/components/Busy.svelte';
  import ContextMenu from './lib/components/ContextMenu.svelte';
  import Confirm from './lib/components/Confirm.svelte';
  import BatchRename from './lib/components/BatchRename.svelte';
  import { updates } from './lib/state/updates.svelte';
  import { inArchive } from './lib/core/archive';
  import ProjectBoard from './lib/components/ProjectBoard.svelte';
  import WikiEditor from './lib/components/WikiEditor.svelte';
  import OverlayTool from './lib/components/OverlayTool.svelte';
  import BagOverview from './lib/components/BagOverview.svelte';
  import WikiSettings from './lib/components/WikiSettings.svelte';
  import WebSync from './lib/components/WebSync.svelte';
  import CollectDialog from './lib/components/CollectDialog.svelte';
  import SubfolderNotice from './lib/components/SubfolderNotice.svelte';
  import SizeSelect from './lib/components/SizeSelect.svelte';
  import { wikis } from './lib/state/wikis.svelte';
  import { board } from './lib/state/board.svelte';
  import { t } from './lib/i18n/index.svelte';
  import { panels } from './lib/state/panels.svelte';
  import PanelPlace from './lib/components/PanelPlace.svelte';
  import ZonesPanel from './lib/components/ZonesPanel.svelte';

  let toolbar = $state<Toolbar>();
  let accent = $state<{ color: string; light: boolean } | null>(null);
  /** A panel in place of the Finder (right click on its button): shown here in this view, on which side. */
  const instead = $derived.by(() => {
    const i = panels.instead;
    if (!i || !panels.isOpen(i.id) || app.presenting) return null;
    const board = app.view === 'board';
    const here = i.id === 'web' || (board ? i.id !== 'side' : i.id === 'side');
    return here ? i : null;
  });
  const tagTargets = $derived(app.tagSource === 'staging' ? app.staging : app.selectedEntries);

  // A search also looks below the folder (or everywhere) for matching names.
  $effect(() => {
    void [app.findText, app.contentSearch, app.cwd, app.everywhere, app.home];
    app.scheduleFind();
  });

  // "Keine Dubletten": look for copies again when the files shown change.
  $effect(() => {
    void [app.undated, app.noDupes];
    app.scheduleDupeHide();
  });

  onMount(() => {
    app.init();
    panels.tidy();
    updates.startup();
  });

  const openPreview = () => app.openPreview();

  function typing(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable;
  }

  /** Where ⌘/Ctrl+F searches: in the open document (after a click there or opening it) or in the files. */
  let findInDoc = false;
  $effect(() => {
    if (board.reader) findInDoc = true;
  });
  function pointer(e: PointerEvent) {
    findInDoc = !!board.reader && !!(e.target as HTMLElement).closest?.('.reader, aside.web');
  }

  function key(e: KeyboardEvent) {
    const mod = isToggleKey(e);
    if (mod && e.key.toLowerCase() === 'f' && findInDoc && board.reader) {
      // The open document's search, not the file search.
      board.findSeq++;
      e.preventDefault();
      return;
    }
    if (mod && e.key.toLowerCase() === 'f') {
      toolbar?.focusSearch();
      e.preventDefault();
      return;
    }
    if (wikis.editing !== null || wikis.overlaysOpen || app.view === 'board' || typing(e) || drag.active || app.tagSource || app.preview || app.menu || app.dialog || app.renaming || app.batchRenaming) return;

    const sel = app.selectedEntries;
    const k = e.key.toLowerCase();
    if (mod && e.shiftKey && k === 'n') {
      app.newFolder();
      e.preventDefault();
    } else if (mod && k === 'o') {
      sel.forEach((x) => app.open(x));
      e.preventDefault();
    } else if (e.key === 'F2' || (isMac && e.key === 'Enter')) {
      if (sel.length === 1) app.renaming = sel[0].path;
      else if (sel.length > 1 && !sel.some((x) => inArchive(x.path))) app.batchRenaming = sel;
      e.preventDefault();
    } else if ((isMac && mod && e.key === 'Backspace') || (!isMac && e.key === 'Delete')) {
      // In a project, Entf takes files out of the project; they stay on disk.
      if (app.project) app.removeFromProject(sel);
      else app.trash(sel);
      e.preventDefault();
    } else if (mod && e.key.toLowerCase() === 'a') {
      app.selectAll();
      e.preventDefault();
    } else if (e.key === 't' || e.key === 'T') {
      app.openTags();
      e.preventDefault();
    } else if (e.key === 's' && !mod) {
      app.stage(app.selectedEntries);
    } else if (e.key === ' ') {
      openPreview();
      e.preventDefault();
    } else if (e.key === 'Enter') {
      sel.forEach((x) => app.open(x));
    } else if (!mod && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      // The lists of the three-panel and table view walk with the arrow keys.
      if (app.view !== 'panes' && app.view !== 'table') return;
      app.step(e.key === 'ArrowDown' ? 1 : -1, e.shiftKey);
      e.preventDefault();
    } else if (e.key === 'Escape') {
      if (app.funnel) app.setFunnel(null);
      else app.selection.clear();
    } else if ((e.key === 'ArrowUp' && mod) || e.key === 'Backspace') {
      app.up();
    } else if (e.key === '[' && mod) app.back();
    else if (e.key === ']' && mod) app.forward();
  }
</script>

<svelte:window onkeydown={key} onpointerdowncapture={pointer} />

<div class="app" class:covered={app.covering} class:aqua-in={app.coverAnim === 'in'} class:aqua-out={app.coverAnim === 'out'} style:--cover-top="{app.covering ? app.coverInset : 0}px">
  <!-- The top bar spans the whole window, above the sidebar too. -->
  {#if !app.presenting}<Toolbar bind:this={toolbar} {accent} />{/if}
  <div class="body">
  {#if app.sidebarOpen && !app.presenting}<Sidebar />{/if}
  <main>
    {#if !app.presenting && launcher.open}<LauncherBar />{/if}
    <div
      class="work"
      class:no-finder={instead && (instead.id === 'side' || instead.id === 'web')}
      class:board-right={instead && instead.side === 'right' && instead.id !== 'side' && instead.id !== 'web'}
      class:instead-left={instead?.side === 'left'}
      class:instead-right={instead?.side === 'right'}
      data-instead={instead?.id}
    >
      {#if app.view === 'board'}<ProjectBoard instead={instead && instead.id !== 'web' && instead.id !== 'side' ? instead : null} />{:else if app.view === 'leinwand' && !app.dupes}<Leinwand />{:else}<Canvas />{/if}
      {#if (app.stuck || app.truncNotice) && app.view !== 'board' && !(app.view === 'leinwand' && !app.dupes)}<SubfolderNotice />{/if}
      {#if launcher.open && launcher.spread && !app.presenting}<Launcher stack={launcher.spread} />{/if}
      {#if app.pane && app.view !== 'board'}<SidePane />{/if}
      {#if web.open}<WebPane />{/if}
    </div>
    <Tray onTag={() => (app.tagSource = 'staging')} />
  </main>
  {#if app.zonesOpen && !app.presenting}<ZonesPanel />{/if}
  </div>

  <DropBar />
  <DropGrid />
  {#if app.preview}<Preview onaccent={(c) => (accent = c)} />{/if}
  {#if app.tagSource && tagTargets.length}<TagBar targets={tagTargets} onclose={() => (app.tagSource = null)} />{/if}
  {#if app.sizeSelectOpen}<SizeSelect onclose={() => (app.sizeSelectOpen = false)} />{/if}
  {#if wikis.editing !== null}<WikiEditor onclose={() => ((wikis.editing = null), (wikis.preset = null))} />{/if}
  {#if wikis.overlaysOpen}<OverlayTool onclose={() => (wikis.overlaysOpen = false)} />{/if}
  {#if wikis.overviewOpen}<BagOverview onclose={() => (wikis.overviewOpen = false)} />{/if}
  {#if wikis.settingsOpen}<WikiSettings />{/if}
  {#if wikis.webSync}<WebSync />{/if}
  {#if web.collectDialog}<CollectDialog />{/if}
  {#if app.gridEditorOpen}<GridEditor onclose={() => (app.gridEditorOpen = false)} />{/if}
  {#if app.menu}<ContextMenu onTag={() => (app.tagSource = 'selection')} onPreview={openPreview} />{/if}
  {#if app.dialog}<Confirm />{/if}
  {#if app.batchRenaming}<BatchRename />{/if}
  <PanelPlace />
  <Toasts />
  <Busy />
  <DragGhost />
</div>

<style>
  .app {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100vh;
    /* Covering the screen: the camera notch stays free above the bar. */
    padding-top: var(--cover-top, 0px);
    transform-origin: 50% 0;
  }
  .app.covered {
    background: var(--band-bar, var(--bg-elev));
  }
  /* Opened from the menu-bar icon: zooms in from the top, and back again (as windows did in Aqua). */
  .app.aqua-in {
    animation: aqua-in 0.24s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .app.aqua-out {
    animation: aqua-out 0.2s ease-in forwards;
  }
  @keyframes aqua-in {
    from {
      transform: scale(0.08);
      border-radius: 40px;
      opacity: 0.4;
    }
  }
  @keyframes aqua-out {
    to {
      transform: scale(0.08);
      border-radius: 40px;
      opacity: 0;
    }
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  main {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .work {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .work > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }
  /* A panel in place of the Finder: it takes the Finder's room, left or right of the other panel. */
  .work.no-finder > :global(:first-child) {
    display: none;
  }
  .work[data-instead='side'] > :global(aside.pane),
  .work[data-instead='web'] > :global(aside.web) {
    flex: 1;
    width: auto !important;
    min-width: 0;
  }
  .work.no-finder.instead-left[data-instead='side'] > :global(aside.pane),
  .work.no-finder.instead-left[data-instead='web'] > :global(aside.web) {
    order: -1;
  }
  .work.no-finder.instead-right[data-instead='side'] > :global(aside.pane),
  .work.no-finder.instead-right[data-instead='web'] > :global(aside.web) {
    order: 5;
  }
  .work.board-right > :global(:first-child) {
    order: 5;
  }
</style>
