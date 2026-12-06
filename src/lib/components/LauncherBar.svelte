<script lang="ts">
  /**
   * The launcher under the toolbar: one stack per function, the user's own stacks
   * and "all programs". Each stack shows the icons it holds, fanned like a deck,
   * with a large caption. A click spreads it over the work area; programs dropped
   * on an own stack become aliases there, on a function stack they get that function.
   */
  import { app } from '../state/app.svelte';
  import { apps } from '../state/apps.svelte';
  import { drag } from '../state/drag.svelte';
  import { launcher } from '../state/launcher.svelte';
  import { stacksOf } from '../core/launcher';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import { t } from '../i18n/index.svelte';

  $effect(() => {
    void apps.load();
  });

  const stacks = $derived(
    stacksOf(
      apps.categories.map((c) => ({ key: c, label: apps.label(c), items: apps.inCategory(c) })),
      launcher.tabs,
      { label: t('apps.all'), items: apps.list }
    )
  );

  function add(e: MouseEvent) {
    const id = launcher.addTab();
    launcher.show('tab:' + id, e.currentTarget as HTMLElement);
  }

  function hit(kind: string, key: string) {
    return drag.active && drag.hit?.kind === kind && drag.hit.key === key;
  }

  function openFolder() {
    const f = apps.folders[0];
    if (f) {
      launcher.spread = null;
      void app.navigate(f);
    }
  }

  /** Turn the vertical wheel into sideways scrolling. */
  function wheel(e: WheelEvent) {
    const el = e.currentTarget as HTMLElement;
    if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
      el.scrollLeft += e.deltaY;
      e.preventDefault();
    }
  }
</script>

<nav class="strip" aria-label={t('apps.title')} onwheel={wheel}>
  {#if apps.loading && !apps.loaded}<span class="note">{t('apps.loading')}</span>{/if}
  {#each stacks as s (s.key)}
    {@const own = s.key.startsWith('tab:')}
    {@const id = own ? s.key.slice(4) : s.key.startsWith('cat:') ? s.key.slice(4) : ''}
    <button
      class="stack"
      class:on={launcher.spread === s.key}
      class:own
      class:hit={own ? hit('apptab', id) : hit('appcat', id)}
      data-drop={own ? 'apptab' : s.key.startsWith('cat:') ? 'appcat' : undefined}
      data-key={id}
      title={own ? t('launcher.ownHint') : t('launcher.stackHint')}
      onclick={(e) => launcher.show(s.key, e.currentTarget)}
    >
      <span class="deck" class:empty={!s.items.length}>
        {#each s.items.slice(0, 4) as a, i (a.path)}
          <span class="card" style:--i={i} style:--n={Math.min(4, s.items.length)}>
            <AppIcon path={a.path} name={a.name} size={40} cat={s.key.startsWith('cat:') ? id : undefined} />
          </span>
        {:else}
          <span class="card ghost"><Icon name="plus" size={18} /></span>
        {/each}
      </span>
      <span class="cap">{s.label}</span>
      <span class="n">{s.items.length}</span>
    </button>
  {/each}
  <button class="stack add" title={t('launcher.addTab')} onclick={add}>
    <span class="deck empty"><span class="card ghost"><Icon name="plus" size={20} /></span></span>
    <span class="cap">{t('launcher.newStack')}</span>
  </button>
  <span class="tools">
    {#if apps.folders.length}<button class="tool" title={t('apps.openFolder')} onclick={openFolder}><Icon name="folder" size={14} /></button>{/if}
    <button class="tool" title={t('apps.reload')} onclick={() => apps.load(true)}><Icon name="sync" size={14} /></button>
    <button class="tool" title={t('launcher.hide')} onclick={() => launcher.toggle(false)}><Icon name="x" size={14} /></button>
  </span>
</nav>

{#if launcher.pending}
  {@const p = launcher.pending}
  {@const target = launcher.tabs.find((x) => x.id === p.to)?.name ?? ''}
  <div class="scrim" role="presentation" onclick={() => launcher.resolve(null)}></div>
  <div class="ask" role="dialog" aria-modal="true">
    <h3>{t('launcher.askTitle', { app: p.alias.name })}</h3>
    <p>{t('launcher.askText', { app: p.alias.name, tabs: p.others.map((o) => '„' + o.name + '“').join(', ') })}</p>
    <button class="btn primary" onclick={() => launcher.resolve('extra')}>{t('launcher.extra', { tab: target })}</button>
    {#each p.others as o (o.id)}
      <button class="btn" onclick={() => launcher.resolve({ drop: o.id })}>{t('launcher.dropIn', { tab: o.name })}</button>
    {/each}
    <button class="btn ghost" onclick={() => launcher.resolve(null)}>{t('launcher.cancel')}</button>
  </div>
{/if}

<style>
  .strip {
    position: relative;
    z-index: 25;
    flex: none;
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 10px 14px 8px;
    border-bottom: 1px solid var(--line);
    background: linear-gradient(180deg, color-mix(in srgb, var(--band-launch) 100%, transparent), color-mix(in srgb, var(--band-launch) 92%, var(--bg-sunken)));
    overflow-x: auto;
    scrollbar-width: none;
  }
  .note {
    align-self: center;
    padding: 0 10px;
    color: var(--fg-faint);
  }
  .stack {
    position: relative;
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 122px;
    padding: 6px 4px 6px;
    border-radius: 14px;
    color: var(--fg);
  }
  .stack:hover {
    background: color-mix(in srgb, var(--bg-sunken) 80%, transparent);
  }
  .stack.on {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 55%, transparent);
  }
  .stack.hit {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  .deck {
    position: relative;
    width: 84px;
    height: 52px;
  }
  /* Fanned like a deck of cards; wider on hover. */
  .card {
    position: absolute;
    left: 50%;
    top: 4px;
    width: 40px;
    height: 40px;
    margin-left: -20px;
    transform: translateX(calc((var(--i) - (var(--n) - 1) / 2) * 11px)) rotate(calc((var(--i) - (var(--n) - 1) / 2) * 7deg));
    transform-origin: 50% 120%;
    transition: transform 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .stack:hover .card,
  .stack.on .card {
    transform: translateX(calc((var(--i) - (var(--n) - 1) / 2) * 16px)) translateY(-2px) rotate(calc((var(--i) - (var(--n) - 1) / 2) * 11deg));
  }
  .card.ghost {
    display: grid;
    place-items: center;
    border-radius: 10px;
    border: 1.5px dashed var(--fg-faint);
    color: var(--fg-faint);
    transform: none;
  }
  .cap {
    max-width: 100%;
    margin-top: 4px;
    font-size: 14px;
    font-weight: 600;
    line-height: 1.2;
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .stack.own .cap {
    color: var(--accent);
  }
  .n {
    font-size: 11px;
    color: var(--fg-faint);
  }
  .stack.add .cap {
    color: var(--fg-faint);
    font-weight: 500;
  }
  .tools {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-left: auto;
    padding-left: 8px;
  }
  .tool {
    display: grid;
    place-items: center;
    width: 26px;
    height: 24px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .tool:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: rgba(0, 0, 0, 0.25);
  }
  .ask {
    position: fixed;
    top: 30%;
    left: 50%;
    z-index: 91;
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 360px;
    padding: 16px;
    border-radius: 12px;
    background: var(--bg-elev);
    box-shadow: var(--shadow);
    transform: translateX(-50%);
  }
  .ask h3 {
    margin: 0 0 4px;
    font-size: 15px;
  }
  .ask p {
    margin: 0 0 8px;
    color: var(--fg-muted);
  }
  .btn.primary {
    background: var(--accent);
    color: #fff;
  }
</style>
