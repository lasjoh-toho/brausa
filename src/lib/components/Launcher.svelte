<script lang="ts">
  /**
   * A stack spread over the work area: its programs fly out of the stack into a
   * grid of large icons. Click starts, files dropped on an icon open with it,
   * dragging an icon onto a stack in the strip files it there (own stack: alias;
   * function: adds that function). Own stacks can be renamed, filled and removed.
   */
  import type { Entry } from '../core/types';
  import type { Alias } from '../core/launcher';
  import type { AppInfo } from '../backend/types';
  import { apps, APP_CATEGORIES, OTHER } from '../state/apps.svelte';
  import { drag } from '../state/drag.svelte';
  import { launcher } from '../state/launcher.svelte';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import { t } from '../i18n/index.svelte';

  let { stack }: { stack: string } = $props();

  const own = $derived(launcher.spreadTab);
  const cat = $derived(stack.startsWith('cat:') ? stack.slice(4) : null);
  const title = $derived(own ? own.name : cat ? apps.label(cat) : t('apps.all'));
  const items = $derived<Alias[]>(own ? own.aliases : cat ? apps.inCategory(cat) : apps.list);

  let query = $state('');
  const shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return q ? items.filter((a) => a.name.toLowerCase().includes(q)) : items;
  });

  // Adding programs to an own stack.
  let picking = $state(false);
  let addQuery = $state('');
  const matches = $derived.by(() => {
    if (!own) return [];
    const q = addQuery.trim().toLowerCase();
    const list = apps.list.filter((a) => !own.aliases.some((x) => x.path === a.path));
    return (q ? list.filter((a) => a.name.toLowerCase().includes(q)) : list).slice(0, 40);
  });
  function pick(a: Alias) {
    if (!own) return;
    launcher.drop({ path: a.path, name: a.name }, own.id);
    addQuery = '';
    picking = false;
  }

  // Renaming an own stack (a new one starts with its name selected).
  let naming = $state<string | null>(null);
  $effect(() => {
    if (own && own.aliases.length === 0 && own.name === t('launcher.newTab')) naming = own.name;
  });
  function commit() {
    if (own && naming !== null) launcher.renameTab(own.id, naming);
    naming = null;
  }

  /** Program whose functions are being changed. */
  let editing = $state<string | null>(null);
  const info = (a: Alias): AppInfo => apps.list.find((x) => x.path === a.path) ?? { path: a.path, name: a.name, categories: [], exts: [], kinds: [] };
  const catsOf = (a: Alias) => apps.categoriesOf(info(a)).filter((c) => c !== OTHER);

  function entryOf(a: Alias): Entry {
    return { path: a.path, name: a.name, ext: 'app', kind: 'file', size: 0, mtime: 0, ctime: 0, tags: [] };
  }

  /** The icons fly out of the stack in the strip, one after the other. */
  function flyOut(node: HTMLElement, i: number) {
    const r = node.getBoundingClientRect();
    const dx = launcher.origin.x - (r.left + r.width / 2);
    const dy = launcher.origin.y - (r.top + r.height / 2);
    if (!launcher.origin.x || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    node.animate(
      [
        { transform: `translate(${dx}px, ${dy}px) scale(0.35) rotate(${(i % 5) * 6 - 12}deg)`, opacity: 0 },
        { opacity: 1, offset: 0.35 },
        { transform: 'none', opacity: 1 }
      ],
      { duration: 420, delay: Math.min(i, 30) * 14, easing: 'cubic-bezier(0.2, 0.85, 0.25, 1)', fill: 'backwards' }
    );
  }

  const over = (a: Alias) => drag.active && drag.hit?.kind === 'appalias' && drag.hit.path === a.path;

  /** Start a program: the launcher closes completely (strip and spread). */
  function start(a: Alias) {
    void apps.launch(info(a));
    launcher.toggle(false);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && !naming && !editing && (launcher.spread = null)} />

<section class="spread" data-drop={own ? 'apptab' : undefined} data-key={own?.id}>
  <header>
    {#if own && naming !== null}
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="rename"
        bind:value={naming}
        autofocus
        onfocus={(e) => (e.currentTarget as HTMLInputElement).select()}
        onkeydown={(e) => (e.key === 'Enter' ? commit() : e.key === 'Escape' && (naming = null))}
        onblur={commit}
      />
    {:else}
      <h2 title={own ? t('launcher.renameHint') : ''} ondblclick={() => own && (naming = own.name)}>{title}</h2>
    {/if}
    <span class="count">{items.length}</span>
    <span class="grow"></span>
    {#if items.length > 8}
      <input class="filter" bind:value={query} placeholder={t('apps.search')} />
    {/if}
    {#if own}
      <div class="adder">
        <input
          bind:value={addQuery}
          placeholder={t('launcher.addProgram')}
          onfocus={() => (picking = true)}
          onblur={() => setTimeout(() => (picking = false), 150)}
          onkeydown={(e) => {
            if (e.key === 'Enter' && matches[0]) pick(matches[0]);
            if (e.key === 'Escape') (e.currentTarget as HTMLInputElement).blur();
          }}
        />
        {#if picking}
          <div class="pick">
            {#each matches as a (a.path)}
              <button onmousedown={(e) => e.preventDefault()} onclick={() => pick(a)}><AppIcon path={a.path} name={a.name} size={20} />{a.name}</button>
            {:else}
              <div class="none">{apps.loading ? t('apps.loading') : t('launcher.noMatch')}</div>
            {/each}
          </div>
        {/if}
      </div>
      <button class="ib" title={t('common.rename')} onclick={() => (naming = own.name)}><Icon name="pencil" size={14} /></button>
      <button class="ib" title={t('launcher.removeTab')} onclick={() => launcher.removeTab(own.id)}><Icon name="trash" size={14} /></button>
    {:else if cat && apps.custom.includes(cat)}
      <button class="ib" title={t('apps.removeCategory')} onclick={() => ((launcher.spread = null), apps.removeCustom(cat))}><Icon name="trash" size={14} /></button>
    {/if}
    <button class="ib" title={t('launcher.fold')} onclick={() => (launcher.spread = null)}><Icon name="x" size={16} /></button>
  </header>

  {#if shown.length}
    <div class="grid">
      {#each shown as a, i (a.path)}
        <div
          class="alias"
          class:hit={over(a)}
          role="button"
          tabindex="0"
          title={t('launcher.launch')}
          data-drop="appalias"
          data-path={a.path}
          data-key={own?.id ?? ''}
          use:flyOut={i}
          onpointerdown={(e) =>
            drag.begin(
              e,
              () => [entryOf(a)],
              'launcher',
              (ev) => !(ev.target as HTMLElement).closest('.rm, .cats') && start(a),
              { data: { alias: { path: a.path, name: a.name }, fromTab: own?.id }, accepts: ['apptab', 'appalias', 'appcat'], title: a.name }
            )}
          onkeydown={(e) => e.key === 'Enter' && start(a)}
        >
          <AppIcon path={a.path} name={a.name} size={64} cat={cat ?? undefined} />
          <div class="label">{a.name}</div>
          {#if own}
            <button
              class="rm"
              title={t('launcher.removeAlias')}
              onpointerdown={(e) => e.stopPropagation()}
              onclick={(e) => (e.stopPropagation(), launcher.removeAlias(own.id, a.path))}><Icon name="x" size={11} /></button
            >
          {:else}
            <button
              class="rm"
              class:on={editing === a.path}
              title={t('apps.editCategories')}
              onpointerdown={(e) => e.stopPropagation()}
              onclick={(e) => (e.stopPropagation(), (editing = editing === a.path ? null : a.path))}><Icon name="pencil" size={11} /></button
            >
          {/if}
          {#if editing === a.path}
            <div class="cats" role="group" onpointerdown={(e) => e.stopPropagation()}>
              {#each [...APP_CATEGORIES, ...apps.custom] as c (c)}
                <label><input type="checkbox" checked={catsOf(a).includes(c)} onchange={() => apps.toggleCategory(info(a), c)} />{apps.label(c)}</label>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {:else}
    <p class="empty"><Icon name="grid" size={28} /><span>{own ? t('launcher.empty') : t('launcher.noMatch')}</span></p>
  {/if}
</section>

<style>
  .spread {
    position: absolute;
    inset: 0;
    z-index: 20;
    overflow-y: auto;
    padding: 20px 28px 110px;
    background: var(--band-work);
    animation: spread-in 0.18s ease-out;
  }
  @keyframes spread-in {
    from {
      opacity: 0;
    }
  }
  :global(body.dragging) .spread[data-drop]:hover {
    background: color-mix(in srgb, var(--accent-soft) 40%, var(--band-work));
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 22px;
  }
  h2 {
    margin: 0;
    font-size: 24px;
    letter-spacing: -0.01em;
  }
  .rename {
    font-size: 22px;
    font-weight: 650;
    padding: 2px 8px;
    border-radius: 8px;
    border: 1px solid var(--accent);
    background: var(--bg-elev);
    color: var(--fg);
  }
  .count {
    font-size: 14px;
    color: var(--fg-faint);
  }
  .grow {
    flex: 1;
  }
  .filter,
  .adder input {
    width: 220px;
    padding: 6px 10px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--bg-elev);
    color: var(--fg);
    outline: none;
  }
  .adder {
    position: relative;
  }
  .pick {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 5;
    width: 280px;
    max-height: 340px;
    overflow-y: auto;
    padding: 4px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--bg-elev);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.25);
  }
  .pick button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 5px 8px;
    border-radius: 6px;
    text-align: left;
    color: var(--fg);
  }
  .pick button:hover {
    background: var(--accent-soft);
  }
  .none {
    padding: 6px 8px;
    color: var(--fg-faint);
  }
  .ib {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    color: var(--fg-muted);
  }
  .ib:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(118px, 1fr));
    gap: 16px 12px;
  }
  .alias {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    padding: 14px 8px 10px;
    border-radius: 14px;
    cursor: default;
    user-select: none;
  }
  .alias:hover {
    background: color-mix(in srgb, var(--bg-sunken) 85%, transparent);
  }
  .alias.hit {
    background: var(--accent-soft);
    outline: 2px solid var(--accent);
  }
  .label {
    max-width: 100%;
    text-align: center;
    font-size: 13.5px;
    line-height: 1.25;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .rm {
    position: absolute;
    top: 4px;
    right: 4px;
    display: none;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .alias:hover .rm,
  .rm.on {
    display: grid;
  }
  .rm:hover,
  .rm.on {
    background: var(--bg);
    color: var(--fg);
  }
  .cats {
    position: absolute;
    top: 30px;
    right: 0;
    z-index: 4;
    display: grid;
    gap: 3px;
    min-width: 190px;
    padding: 8px 10px;
    border-radius: 10px;
    background: var(--bg-elev);
    box-shadow:
      var(--shadow),
      0 0 0 1px var(--line);
    font-size: 12.5px;
  }
  .cats label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    max-width: 380px;
    margin: 80px auto;
    text-align: center;
    color: var(--fg-faint);
  }
</style>
