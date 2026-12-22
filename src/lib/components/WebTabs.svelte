<script lang="ts">
  /**
   * The sidebar's "Web" side (ideas from the Search browser): workspaces, each
   * with its own tabs, cookies and sign-ins, and its tabs as a vertical list.
   * Tabs not shown for a while sleep (their page leaves memory) and load again
   * when clicked; a tab can be kept awake.
   */
  import { tick } from 'svelte';
  import { web } from '../state/web.svelte';
  import { filterTabs } from '../core/webtabs';
  import { shortUrl } from '../core/web';
  import Icon from './Icon.svelte';
  import { t } from '../i18n/index.svelte';

  let query = $state('');
  let input = $state<HTMLInputElement>();
  /** A workspace being named: null none, '' a new one, else its id. */
  let naming = $state<string | null>(null);
  let name = $state('');

  const shown = $derived(filterTabs(web.spaceTabs, query));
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

  const options = [0, 5, 10, 20, 30, 60];
</script>

<div class="webtabs">
  <div class="spaces" title={t('webpane.spaceTitle')}>
    {#each web.spaces as s (s.id)}
      {#if naming === s.id}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
      {:else}
        <span class="space" class:on={s.id === web.space}>
          <button onclick={() => web.switchSpace(s.id)} ondblclick={() => startNaming(s.id, spaceName(s.id, s.name))}>{spaceName(s.id, s.name)}</button>
          {#if s.id && s.id === web.space}
            <button class="x" onclick={() => web.removeSpace(s.id)} title={t('webpane.removeSpace')} aria-label={t('webpane.removeSpace')}><Icon name="x" size={10} /></button>
          {/if}
        </span>
      {/if}
    {/each}
    {#if naming === '__new'}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
    {:else}
      <button class="add" onclick={() => startNaming('__new', '')} title={t('webpane.newSpace')} aria-label={t('webpane.newSpace')}><Icon name="plus" size={12} /></button>
    {/if}
  </div>

  <div class="find">
    <Icon name="search" size={12} />
    <input bind:this={input} bind:value={query} placeholder={t('webpane.findTabs')} onkeydown={key} />
    <button class="add" onclick={() => web.newTab()} title={t('webpane.newTab')} aria-label={t('webpane.newTab')}><Icon name="plus" size={12} /></button>
  </div>

  <div class="list" role="list">
    {#each shown as tab (tab.id)}
      <div class="tab" class:on={tab.id === web.activeTab && !web.home} class:asleep={tab.asleep} role="listitem">
        <button class="pick" onclick={() => web.switchTab(tab.id)} title={tab.asleep ? t('webpane.asleep') : tab.url}>
          <Icon name={tab.asleep ? 'moon' : tab.local ? 'folder' : 'globe'} size={12} />
          <span class="title">{tab.title || (tab.url ? shortUrl(tab.url) : t('webpane.home'))}</span>
        </button>
        <span class="acts">
          {#if !tab.asleep && tab.id !== web.activeTab}
            <button onclick={() => web.sleepTab(tab.id)} title={t('webpane.sleepTab')} aria-label={t('webpane.sleepTab')}><Icon name="moon" size={11} /></button>
          {/if}
          <button class:on={tab.awake} onclick={() => web.toggleAwake(tab.id)} title={tab.awake ? t('webpane.keptAwake') : t('webpane.keepAwake')} aria-label={t('webpane.keepAwake')}><Icon name="eye" size={11} /></button>
          <button onclick={() => web.closeTab(tab.id)} title={t('webpane.closeTab')} aria-label={t('webpane.closeTab')}><Icon name="x" size={11} /></button>
        </span>
      </div>
    {:else}
      <p class="none">{web.spaceTabs.length ? t('webpane.nothingFound') : t('webpane.noSpaceTabs')}</p>
    {/each}
  </div>

  <label class="sleep">
    <Icon name="moon" size={11} />
    {t('webpane.sleepAfter')}
    <select value={web.sleepMinutes} onchange={(e) => web.setSleepMinutes(Number((e.target as HTMLSelectElement).value))}>
      {#each options as m (m)}<option value={m}>{m ? t('webpane.minutes', { n: m }) : t('webpane.never')}</option>{/each}
    </select>
  </label>
</div>

<style>
  .webtabs {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 8px;
    min-height: 0;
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
    background: var(--bg-elev);
    box-shadow: 0 0 0 1px var(--line);
  }
  .space.on {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .space button {
    padding: 3px 9px;
    font-size: 12px;
    color: var(--fg);
  }
  .space .x {
    padding: 3px 6px 3px 0;
    color: var(--fg-faint);
  }
  .add {
    display: inline-flex;
    padding: 4px;
    border-radius: 6px;
    color: var(--fg-dim, var(--fg));
  }
  .add:hover,
  .acts button:hover {
    background: var(--hover, rgb(0 0 0 / 0.06));
  }
  .name {
    width: 120px;
    padding: 3px 8px;
    font-size: 12px;
    border-radius: 999px;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 4px 4px 8px;
    border-radius: 8px;
    background: var(--bg-elev);
    box-shadow: 0 0 0 1px var(--line);
    color: var(--fg-faint);
  }
  .find input {
    flex: 1;
    min-width: 0;
    border: none;
    background: none;
    font-size: 12.5px;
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
    border-radius: 7px;
  }
  .tab:hover {
    background: var(--hover, rgb(0 0 0 / 0.05));
  }
  .tab.on {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .tab.asleep .pick {
    opacity: 0.55;
  }
  .pick {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 8px;
    font-size: 12.5px;
    color: var(--fg);
    text-align: left;
  }
  .pick :global(svg) {
    flex: none;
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
  .acts button.on {
    color: var(--accent);
  }
  .none {
    margin: 4px 8px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .sleep {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    font-size: 11.5px;
    color: var(--fg-faint);
  }
  .sleep select {
    font-size: 11.5px;
  }
</style>
