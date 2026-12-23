<script lang="ts">
  /**
   * The sidebar's "Web" side, built after the Search browser: pinned pages as
   * letter squares at the top, below them the open tabs of this workspace (only
   * open tabs: the history is the clock in the web panel), "+ New tab", and at
   * the bottom the workspaces, each with its own tabs, cookies and sign-ins.
   * A page opens in one tab only. Tabs not shown for a while sleep (their page
   * leaves memory) and load again when clicked; drag a tab to sort it.
   */
  import { tick } from 'svelte';
  import { web } from '../state/web.svelte';
  import { filterTabs } from '../core/webtabs';
  import { shortUrl } from '../core/web';
  import Icon from './Icon.svelte';
  import { t, tn } from '../i18n/index.svelte';
  import { siteOf } from '../core/webtabs';

  /** A tab's mark: the first letter of its site (Search shows favicons as letters, too). */
  const letter = (url: string) => (siteOf(url).replace(/^(m|mobile|de|en)\./, '')[0] ?? '·').toUpperCase();
  /** A colour per workspace. */
  const hue = (i: number) => [212, 150, 28, 280, 340, 190, 95][i % 7];
  const asleep = $derived(web.tabs.filter((x) => x.asleep && x.url).length);

  let query = $state('');
  let input = $state<HTMLInputElement>();
  /** A workspace being named: null none, '' a new one, else its id. */
  let naming = $state<string | null>(null);
  let name = $state('');

  const pinned = $derived(web.spaceTabs.filter((x) => x.pinned));
  const shown = $derived(filterTabs(query ? web.spaceTabs : web.spaceTabs.filter((x) => !x.pinned), query));

  /** Dragging a tab to sort it: the tab dragged and the row it would land before. */
  let dragId = $state<number | null>(null);
  let overId = $state<number | null | 'end'>(null);
  function dragStart(e: DragEvent, id: number) {
    dragId = id;
    e.dataTransfer?.setData('text/plain', String(id));
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }
  function dragOver(e: DragEvent, id: number | 'end') {
    if (dragId === null) return;
    e.preventDefault();
    overId = id;
  }
  function drop(e: DragEvent, pin: boolean) {
    e.preventDefault();
    if (dragId !== null) {
      const tab = web.tabs.find((x) => x.id === dragId);
      // Onto the squares: pinned; from the squares into the list: unpinned.
      if (tab && !!tab.pinned !== pin) web.togglePin(dragId);
      if (!pin) web.moveTab(dragId, overId === 'end' || overId === null ? null : overId);
    }
    dragId = overId = null;
  }
  const spaceName = (id: string, n: string) => (id ? n : n || t('webpane.firstSpace'));

  // ⌘K (also from inside a page): put the cursor in the search.
  let seen = web.findTabs;
  $effect(() => {
    if (web.findTabs === seen) return;
    seen = web.findTabs;
    void tick().then(() => (input?.focus(), input?.select()));
  });

  function startNaming(id: string, current: string) {
    naming = id;
    name = current;
  }

  function finishNaming() {
    if (naming === null) return;
    if (naming === '__new') {
      if (name.trim()) web.addSpace(name);
    } else web.renameSpace(naming, name);
    naming = null;
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && shown[0]) {
      web.switchTab(shown[0].id);
      query = '';
    } else if (e.key === 'Escape') query = '';
  }

</script>

<div class="webtabs">
  <div class="find">
    <Icon name="search" size={12} />
    <input bind:this={input} bind:value={query} placeholder={t('webpane.findTabs')} onkeydown={key} />
  </div>

  <!-- Pinned pages: letter squares, as in Search. Drop a tab here to pin it. -->
  <div class="pins" role="list" class:target={dragId !== null} ondragover={(e) => dragId !== null && e.preventDefault()} ondrop={(e) => drop(e, true)}>
    {#each pinned as tab (tab.id)}
      <button
        class="pin"
        class:on={tab.id === web.activeTab && !web.home}
        class:asleep={tab.asleep}
        draggable="true"
        ondragstart={(e) => dragStart(e, tab.id)}
        ondragend={() => (dragId = overId = null)}
        onclick={() => web.switchTab(tab.id)}
        oncontextmenu={(e) => (e.preventDefault(), web.togglePin(tab.id))}
        title={(tab.title || tab.url) + ' – ' + t('webpane.unpinHint')}>{letter(tab.url)}</button
      >
    {:else}
      {#if dragId !== null}<span class="pinhint">{t('webpane.pinHint')}</span>{/if}
    {/each}
  </div>

  <div class="section">
    <span>{t('webpane.openTabs')}</span>
    <span>{web.spaceTabs.filter((x) => !x.pinned).length}</span>
  </div>
  <div class="list" role="list" ondragover={(e) => dragOver(e, 'end')} ondrop={(e) => drop(e, false)}>
    {#each shown as tab (tab.id)}
      <div
        class="tab"
        class:on={tab.id === web.activeTab && !web.home}
        class:asleep={tab.asleep}
        class:over={overId === tab.id && dragId !== tab.id}
        role="listitem"
        draggable="true"
        ondragstart={(e) => dragStart(e, tab.id)}
        ondragend={() => (dragId = overId = null)}
        ondragover={(e) => (e.stopPropagation(), dragOver(e, tab.id))}
        ondrop={(e) => (e.stopPropagation(), drop(e, false))}
        onauxclick={(e) => e.button === 1 && web.closeTab(tab.id)}
      >
        <button class="pick" onclick={() => web.switchTab(tab.id)} title={tab.asleep ? t('webpane.asleep') : tab.url}>
          <span class="fav">{tab.local ? '⌂' : letter(tab.url)}</span>
          <span class="title">{tab.title || (tab.url ? shortUrl(tab.url) : t('webpane.home'))}</span>
        </button>
        <span class="acts">
          {#if !tab.asleep && tab.id !== web.activeTab}
            <button onclick={() => web.sleepTab(tab.id)} title={t('webpane.sleepTab')} aria-label={t('webpane.sleepTab')}><Icon name="moon" size={11} /></button>
          {/if}
          {#if !tab.local && tab.url}
            <button onclick={() => web.togglePin(tab.id)} title={t('webpane.pinTab')} aria-label={t('webpane.pinTab')}><Icon name="star" size={11} /></button>
          {/if}
          <button class:on={tab.awake} onclick={() => web.toggleAwake(tab.id)} title={tab.awake ? t('webpane.keptAwake') : t('webpane.keepAwake')} aria-label={t('webpane.keepAwake')}><Icon name="eye" size={11} /></button>
          <button onclick={() => web.closeTab(tab.id)} title={t('webpane.closeTab')} aria-label={t('webpane.closeTab')}><Icon name="x" size={11} /></button>
        </span>
      </div>
    {:else}
      {#if query}<p class="none">{t('webpane.nothingFound')}</p>{/if}
    {/each}
    <button class="newtab" class:over={overId === 'end' && dragId !== null} onclick={() => web.newTab()}><Icon name="plus" size={11} />{t('webpane.newTab')}<span class="kbd">⌘T</span></button>
  </div>

  <div class="foot">
    {#if asleep}
      <p class="sleeping"><Icon name="moon" size={11} />{tn('webpane.sleeping', asleep)}</p>
    {/if}
    <!-- Workspaces at the bottom, each in its own colour (double click renames). -->
    <div class="spaces" title={t('webpane.spaceTitle')}>
      {#each web.spaces as s, i (s.id)}
        {#if naming === s.id}
          <!-- svelte-ignore a11y_autofocus -->
          <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
        {:else}
          <span class="space" class:on={s.id === web.space} style:--h={hue(i)}>
            <button onclick={() => web.switchSpace(s.id)} ondblclick={() => startNaming(s.id, spaceName(s.id, s.name))}><i></i>{spaceName(s.id, s.name)}</button>
            {#if s.id && s.id === web.space}
              <button class="x" onclick={() => web.removeSpace(s.id)} title={t('webpane.removeSpace')} aria-label={t('webpane.removeSpace')}><Icon name="x" size={9} /></button>
            {/if}
          </span>
        {/if}
      {/each}
      {#if naming === '__new'}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
      {:else}
        <button class="addspace" onclick={() => startNaming('__new', '')} title={t('webpane.newSpace')} aria-label={t('webpane.newSpace')}><Icon name="plus" size={11} /></button>
      {/if}
    </div>
  </div>
</div>

<style>
  .webtabs {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 10px;
    min-height: 100%;
  }
  .pins {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    border-radius: 9px;
  }
  .pins.target {
    min-height: 36px;
    outline: 1px dashed var(--line);
  }
  .pin {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-faint);
    background: color-mix(in srgb, var(--fg) 5%, transparent);
  }
  .pin:hover {
    background: color-mix(in srgb, var(--fg) 9%, transparent);
  }
  .pin.on {
    color: var(--fg);
    background: color-mix(in srgb, var(--fg) 12%, transparent);
  }
  .pin.asleep {
    opacity: 0.6;
  }
  .pinhint {
    padding: 9px 8px;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .section {
    display: flex;
    justify-content: space-between;
    margin: 6px 4px 0;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  .tab.over,
  .newtab.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .kbd {
    margin-left: auto;
    font-size: 10.5px;
    opacity: 0.7;
  }
  .spaces {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .space {
    display: inline-flex;
    align-items: center;
    border-radius: 999px;
  }
  .space button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .space i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: hsl(var(--h) 62% 52%);
    opacity: 0.6;
  }
  .space.on {
    background: color-mix(in srgb, var(--fg) 7%, transparent);
  }
  .space.on button {
    color: var(--fg);
  }
  .space.on i {
    opacity: 1;
  }
  .space .x {
    padding: 3px 6px 3px 0;
  }
  .addspace {
    display: inline-flex;
    padding: 4px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .name {
    width: 130px;
    padding: 3px 8px;
    font-size: 12px;
    border-radius: 8px;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 9px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--fg) 5%, transparent);
    color: var(--fg-faint);
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    font-size: 13px;
    outline: none;
    color: var(--fg);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .tab {
    display: flex;
    align-items: center;
    border-radius: 8px;
  }
  .tab:hover {
    background: color-mix(in srgb, var(--fg) 4%, transparent);
  }
  .tab.on {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }
  .tab.asleep .title {
    color: var(--fg-faint);
  }
  .pick {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 8px;
    font-size: 13px;
    color: var(--fg);
    text-align: left;
  }
  .fav {
    flex: none;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 4px;
    font-size: 9px;
    font-weight: 600;
    color: var(--fg-faint);
    background: color-mix(in srgb, var(--fg) 7%, transparent);
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .acts {
    display: none;
    gap: 1px;
    padding-right: 4px;
  }
  .tab:hover .acts,
  .acts:has(.on) {
    display: flex;
  }
  .acts button {
    display: inline-flex;
    padding: 3px;
    border-radius: 5px;
    color: var(--fg-faint);
  }
  .acts button:hover {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }
  .acts button.on {
    color: var(--accent);
  }
  .newtab {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 10px;
    font-size: 13px;
    color: var(--fg-faint);
    text-align: left;
  }
  .newtab:hover {
    color: var(--fg);
  }
  .none {
    margin: 4px 8px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .foot {
    margin-top: auto;
    padding-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .sleeping {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 8px 10px;
    border-radius: 9px;
    background: color-mix(in srgb, var(--fg) 4%, transparent);
  }
</style>
