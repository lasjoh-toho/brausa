<script lang="ts">
  /**
   * Dialog instead of a warning line: Stream read WALK_LIMIT files and stopped,
   * or brausa hung in a folder last time. Offers folder mode, and while nothing
   * is visible, dropping the search or kind filter. Click outside or Esc closes it.
   */
  import { scale, fade } from 'svelte/transition';
  import { app } from '../state/app.svelte';
  import { WALK_LIMIT } from '../backend/types';
  import { basename } from '../core/paths';
  import { CATEGORIES } from '../core/format';
  import { formatRange } from '../core/dates';
  import Icon from './Icon.svelte';
  import { t, loc } from '../i18n/index.svelte';

  const stuck = $derived(app.stuck);
  const empty = $derived(app.visible.length === 0);
  const folder = $derived(basename(app.cwd) || app.cwd);
  const n = $derived(WALK_LIMIT.toLocaleString(loc()));

  function close() {
    if (stuck) app.stuck = null;
    else app.closeTruncNotice();
  }

  function label(f: (typeof app.activeFilters)[number]) {
    if (f.kind === 'search') return t('subfolders.dropSearch', { q: f.label });
    if (f.kind === 'type')
      return t('subfolders.dropType', {
        type: f.label === 'medien' ? t('toolbar.media') : (CATEGORIES.find((c) => c.key === f.label)?.label ?? f.label)
      });
    if (f.kind === 'date') return t('subfolders.dropOther', { f: t('noresults.date', { range: app.dateFilter ? formatRange(app.dateFilter) : '' }) });
    if (f.kind === 'nodupes') return t('subfolders.dropOther', { f: f.label });
    return t('subfolders.dropOther', { f: t('noresults.funnel', { folder: f.label }) });
  }

  function folderMode() {
    app.closeTruncNotice();
    app.setRecursive(false);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && close()} />

<div class="backdrop" role="presentation" transition:fade={{ duration: 120 }} onpointerdown={(e) => e.target === e.currentTarget && close()}>
  <div class="panel" role="dialog" aria-modal="true" aria-labelledby="subfolder-title" transition:scale={{ start: 0.96, duration: 140 }}>
    <button class="x" onclick={close} aria-label={t('common.close')} title={t('common.close')}><Icon name="x" size={14} /></button>
    <div class="badge"><Icon name="stream" size={20} /></div>
    {#if stuck}
      <h2 id="subfolder-title">{t('subfolders.stuckTitle', { place: app.stuckPlace(stuck) })}</h2>
      <p>{t('subfolders.stuckBody')}</p>
      <div class="choices">
        <button class="choice main" onclick={() => app.resumeStuck()}>
          <Icon name="folder" size={16} />
          <span><b>{t('subfolders.stuckResume', { place: app.stuckPlace(stuck) })}</b><small>{t('subfolders.stuckResumeHint')}</small></span>
        </button>
      </div>
    {:else}
      <h2 id="subfolder-title">{t('subfolders.title')}</h2>
      <p>{t(empty && app.activeFilters.length ? 'subfolders.bodyEmpty' : 'subfolders.body', { n, folder })}</p>
      <div class="choices">
        <button class="choice main" onclick={folderMode}>
          <Icon name="folder" size={16} />
          <span><b>{t('subfolders.folderMode')}</b><small>{t('subfolders.folderModeHint')}</small></span>
        </button>
        {#if empty}
          {#each app.activeFilters as f (f.kind)}
            <button class="choice" onclick={() => app.clearFilter(f.kind)}>
              <Icon name={f.kind === 'search' ? 'search' : 'filter'} size={16} />
              <span><b>{label(f)}</b><small>{t('subfolders.dropHint')}</small></span>
            </button>
          {/each}
        {/if}
      </div>
    {/if}
    <div class="foot">
      <button class="btn" onclick={close}>{t(stuck ? 'common.close' : 'subfolders.keep')}</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: absolute;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    padding: 16px;
    background: color-mix(in srgb, var(--bg) 35%, transparent);
    backdrop-filter: blur(2px);
    -webkit-backdrop-filter: blur(2px);
  }
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    width: min(420px, 100%);
    max-height: 100%;
    overflow: auto;
    padding: 24px 20px 16px;
    border-radius: 16px;
    text-align: center;
    background: var(--bg-elev);
    box-shadow:
      var(--shadow),
      0 0 0 1px var(--line);
  }
  .x {
    position: absolute;
    top: 10px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--fg-faint);
    cursor: pointer;
  }
  .x:hover {
    background: var(--hover, color-mix(in srgb, var(--fg) 8%, transparent));
    color: var(--fg);
  }
  .badge {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  h2 {
    margin: 2px 0 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--fg);
  }
  p {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
    color: var(--fg-muted);
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    margin-top: 6px;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--bg);
    color: var(--fg);
    text-align: left;
    font: inherit;
    cursor: pointer;
  }
  .choice:hover {
    border-color: var(--accent);
  }
  .choice :global(svg) {
    flex: none;
    color: var(--fg-muted);
  }
  .choice.main {
    border-color: transparent;
    background: var(--accent);
    color: #fff;
  }
  .choice.main :global(svg) {
    color: #fff;
  }
  .choice.main small {
    color: rgba(255, 255, 255, 0.82);
  }
  .choice span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .choice b {
    font-size: 13px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .choice small {
    font-size: 11.5px;
    color: var(--fg-muted);
  }
  .foot {
    display: flex;
    justify-content: center;
    width: 100%;
    margin-top: 2px;
  }
</style>
