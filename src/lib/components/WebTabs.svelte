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
  import { t, tn } from '../i18n/index.svelte';
  import { siteOf } from '../core/webtabs';

  /** A tab's mark: the first letter of its site (Search shows favicons as letters, too). */
  const letter = (url: string) => (siteOf(url).replace(/^(m|mobile|de|en)\./, '')[0] ?? '·').toUpperCase();
  const initial = (n: string) => (n.trim()[0] ?? '·').toUpperCase();
  /** A colour per workspace. */
  const hue = (i: number) => [212, 150, 28, 280, 340, 190, 95][i % 7];
  const asleep = $derived(web.tabs.filter((x) => x.asleep && x.url).length);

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
  <!-- Workspaces as small letter squares (as in Search), each in its own colour. -->
  <div class="spaces">
    {#each web.spaces as s, i (s.id)}
      {#if naming === s.id}
        <!-- svelte-ignore a11y_autofocus -->
        <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
      {:else}
        <button
          class="space"
          class:on={s.id === web.space}
          style:--h={hue(i)}
          onclick={() => web.switchSpace(s.id)}
          ondblclick={() => startNaming(s.id, spaceName(s.id, s.name))}
          title={spaceName(s.id, s.name) + ' – ' + t('webpane.spaceTitle')}>{initial(spaceName(s.id, s.name))}</button
        >
      {/if}
    {/each}
    {#if naming === '__new'}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="name" bind:value={name} autofocus placeholder={t('webpane.spaceName')} onblur={finishNaming} onkeydown={(e) => (e.key === 'Enter' ? finishNaming() : e.key === 'Escape' && (naming = null))} />
    {:else}
      <button class="space add" onclick={() => startNaming('__new', '')} title={t('webpane.newSpace')} aria-label={t('webpane.newSpace')}><Icon name="plus" size={12} /></button>
    {/if}
  </div>
  <div class="spacehead">
    <span>{spaceName(web.space, web.spaces.find((x) => x.id === web.space)?.name ?? '')}</span>
    {#if web.space}
      <button onclick={() => web.removeSpace(web.space)} title={t('webpane.removeSpace')} aria-label={t('webpane.removeSpace')}><Icon name="x" size={10} /></button>
    {/if}
  </div>

  <div class="find">
    <Icon name="search" size={12} />
    <input bind:this={input} bind:value={query} placeholder={t('webpane.findTabs')} onkeydown={key} />
  </div>

  <div class="list" role="list">
    {#each shown as tab (tab.id)}
      <div class="tab" class:on={tab.id === web.activeTab && !web.home} class:asleep={tab.asleep} role="listitem">
        <button class="pick" onclick={() => web.switchTab(tab.id)} title={tab.asleep ? t('webpane.asleep') : tab.url}>
          <span class="fav">{tab.local ? '⌂' : letter(tab.url)}</span>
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
      {#if query}<p class="none">{t('webpane.nothingFound')}</p>{/if}
    {/each}
    <button class="newtab" onclick={() => web.newTab()}><Icon name="plus" size={11} />{t('webpane.newTab')}</button>
  </div>

  <div class="foot">
    {#if asleep}
      <p class="sleeping"><Icon name="moon" size={11} />{tn('webpane.sleeping', asleep)}</p>
    {/if}
    <label class="sleep">
      {t('webpane.sleepAfter')}
      <select value={web.sleepMinutes} onchange={(e) => web.setSleepMinutes(Number((e.target as HTMLSelectElement).value))}>
        {#each options as m (m)}<option value={m}>{m ? t('webpane.minutes', { n: m }) : t('webpane.never')}</option>{/each}
      </select>
    </label>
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
  .spaces {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .space {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-faint);
    background: color-mix(in srgb, var(--fg) 5%, transparent);
  }
  .space:hover {
    background: color-mix(in srgb, var(--fg) 9%, transparent);
  }
  .space.on {
    color: #fff;
    background: hsl(var(--h) 62% 52%);
  }
  .space.add {
    background: none;
  }
  .name {
    width: 130px;
    padding: 4px 8px;
    font-size: 12px;
    border-radius: 8px;
  }
  .spacehead {
    display: flex;
    align-items: center;
    gap: 4px;
    margin: 4px 2px 0;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  .spacehead button {
    display: inline-flex;
    padding: 2px;
    border-radius: 4px;
    color: var(--fg-faint);
    opacity: 0;
  }
  .spacehead:hover button {
    opacity: 1;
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
  .sleep {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .sleep select {
    font-size: 11.5px;
    border: none;
    background: none;
    color: var(--fg-faint);
  }
</style>
