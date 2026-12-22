<script lang="ts">
  /**
   * The panel on the right (full height): the drop zones above, the tags below.
   * Files dragged onto a zone go there (or get its tag), files dragged onto a tag
   * get that tag. A click on a folder zone opens it; a click on a tag tags the
   * selection.
   */
  import { app } from '../state/app.svelte';
  import { drag } from '../state/drag.svelte';
  import { tagColor } from '../core/tags';
  import Icon from './Icon.svelte';
  import { t } from '../i18n/index.svelte';

  const zones = $derived(app.gridConfig.cells.map((c, i) => ({ c, i })).filter((x) => !!x.c));
  const tags = $derived([...app.knownTags].sort((a, b) => a.localeCompare(b)));
  const count = (tag: string) => app.tagIndex.get(tag) ?? 0;

  function clickTag(tag: string) {
    const sel = app.selectedEntries;
    if (sel.length) void app.patchMeta(sel, { addTags: [tag] }, t('drag.tagAssigned', { tag }));
    else app.toast(t('app.tagsSelect'));
  }
</script>

<aside class="zones-panel">
  <header>
    <Icon name="dropIn" size={15} />
    <span>{t('toolbar.drop')}</span>
    <span class="grow"></span>
    <button class="icon-btn" title={t('sidebar.zonesEdit')} aria-label={t('sidebar.zonesEdit')} onclick={() => (app.gridEditorOpen = true)}><Icon name="gear" size={13} /></button>
    <button class="icon-btn" title={t('common.close')} aria-label={t('common.close')} onclick={() => app.toggleZones(false)}><Icon name="x" size={13} /></button>
  </header>
  <div class="list">
    {#each zones as { c, i } (i)}
      {#if c}
        <button
          class="row"
          class:hit={drag.hit?.kind === 'grid-cell' && drag.hit.cell === i}
          data-drop="grid-cell"
          data-cell={i}
          style:--c={c.tag ? tagColor(c.tag) : 'var(--accent)'}
          title={c.path ?? '#' + c.tag}
          onclick={() => c.path && app.navigate(c.path)}
        >
          <Icon name={c.tag ? 'tag' : 'folder'} size={15} />
          <span class="name">{c.label}</span>
        </button>
      {/if}
    {:else}
      <p class="empty">{t('zones.empty')}</p>
    {/each}
  </div>

  <header class="second">
    <Icon name="tag" size={15} />
    <span>{t('zones.tags')}</span>
    <span class="grow"></span>
    <button class="icon-btn" title={t('toolbar.tagHint')} aria-label={t('toolbar.tagHint')} onclick={() => app.openTags()}><Icon name="plus" size={13} /></button>
  </header>
  <div class="list tags">
    {#each tags as tag (tag)}
      <button
        class="row"
        class:hit={drag.hit?.kind === 'tag' && drag.hit.key === tag}
        data-drop="tag"
        data-key={tag}
        style:--c={tagColor(tag)}
        title={t('zones.tagHint', { tag })}
        onclick={() => clickTag(tag)}
      >
        <span class="dot"></span>
        <span class="name">{tag}</span>
        {#if count(tag)}<span class="n">{count(tag)}</span>{/if}
      </button>
    {:else}
      <p class="empty">{t('zones.noTags')}</p>
    {/each}
  </div>
</aside>

<style>
  .zones-panel {
    flex: none;
    display: flex;
    flex-direction: column;
    width: 250px;
    min-height: 0;
    border-left: 1px solid var(--line);
    background: var(--band-side);
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 8px 0 14px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  header.second {
    border-top: 1px solid var(--line);
  }
  .grow {
    flex: 1;
  }
  .icon-btn {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .icon-btn:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .list {
    flex: none;
    max-height: 50%;
    overflow-y: auto;
    padding: 0 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .list.tags {
    flex: 1;
    max-height: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 32px;
    padding: 0 10px;
    border-radius: 8px;
    font-size: 14px;
    color: var(--fg);
    text-align: left;
  }
  .row :global(svg) {
    flex: none;
    color: var(--c);
  }
  .row:hover {
    background: var(--bg-sunken);
  }
  :global(body.dragging) .row {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 45%, transparent);
  }
  .row.hit {
    background: var(--c);
    color: #fff;
  }
  .row.hit :global(svg) {
    color: #fff;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--c);
  }
  .n {
    font-size: 11px;
    color: var(--fg-faint);
  }
  .row.hit .n {
    color: #fff;
  }
  .empty {
    margin: 4px 10px;
    font-size: 12px;
    color: var(--fg-faint);
  }
</style>
