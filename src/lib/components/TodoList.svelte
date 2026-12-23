<script lang="ts">
  /**
   * The sidebar's "Todo" side: the to-do list. Text, links and files dragged
   * here (from the web panel, the Finder, a document) become to-dos that link
   * back to where they came from. The list lives in a wiki and syncs with it.
   */
  import { onMount } from 'svelte';
  import { todo } from '../state/todo.svelte';
  import { wikis } from '../state/wikis.svelte';
  import { drag } from '../state/drag.svelte';
  import { app } from '../state/app.svelte';
  import { web } from '../state/web.svelte';
  import { sourceLabel, type Todo } from '../core/todo';
  import Icon from './Icon.svelte';
  import { t, tn } from '../i18n/index.svelte';

  let text = $state('');
  let wikiMenu = $state(false);

  onMount(() => void todo.load());

  async function submit() {
    const v = text.trim();
    if (!v) return;
    const url = /^https?:\/\/\S+$/i.test(v) ? v : '';
    text = '';
    await todo.add(url ? { text: '', source: url, sourceTitle: url } : { text: v });
  }

  /** Where it came from: a page opens in the web panel, a file as brausa opens files. */
  async function openSource(x: Todo) {
    if (!x.source) return;
    if (/^https?:/i.test(x.source)) return web.go(x.source);
    const path = x.source.startsWith('file://') ? decodeURI(x.source.slice(7)) : x.source;
    const [e] = await app.backend.entries([path]).catch(() => []);
    if (e) await app.open(e);
    else app.toast(t('todo.sourceGone', { path }), true);
  }

  const hit = $derived(drag.active && drag.hit?.kind === 'todo');
</script>

<div class="todo" class:hit data-drop="todo">
  <div class="head">
    <div class="wiki-pick">
      <button class="wiki" onclick={() => (wikiMenu = !wikiMenu)} title={t('todo.wikiTitle')}>
        <Icon name="book" size={12} />{todo.wiki}<Icon name="chevronDown" size={10} />
      </button>
      {#if wikiMenu}
        <div class="menu" role="menu">
          {#each wikis.recipes as r (r.name)}
            <button class:on={r.name === todo.wiki} onclick={() => ((wikiMenu = false), todo.setWiki(r.name))}>{r.name}</button>
          {/each}
          {#if !wikis.recipes.some((r) => r.name === 'Todo')}
            <button onclick={() => ((wikiMenu = false), todo.setWiki('Todo'))}><Icon name="plus" size={11} />Todo</button>
          {/if}
          <hr />
          <button onclick={() => ((wikiMenu = false), wikis.open(todo.wiki))}><Icon name="gear" size={11} />{t('todo.wikiSettings')}</button>
        </div>
      {/if}
    </div>
    <span class="grow"></span>
    <button class="ic" class:spin={todo.busy} onclick={() => todo.pull()} title={t('todo.pull')} aria-label={t('todo.pull')}><Icon name="sync" size={12} /></button>
    <button class="ic" onclick={() => todo.openWiki()} title={t('todo.openWiki')} aria-label={t('todo.openWiki')}><Icon name="open" size={12} /></button>
  </div>

  <form class="new" onsubmit={(e) => (e.preventDefault(), submit())}>
    <Icon name="plus" size={12} />
    <input bind:value={text} placeholder={t('todo.new')} />
  </form>

  <div class="list" role="list">
    {#each todo.open as x (x.title)}
      {@render row(x)}
    {/each}
  </div>

  {#if todo.done.length}
    <div class="donehead">
      <button class="fold" onclick={() => todo.setShowDone(!todo.showDone)}>
        <Icon name={todo.showDone ? 'chevronDown' : 'chevron'} size={10} />{tn('todo.done', todo.done.length)}
      </button>
      {#if todo.showDone}
        <button class="ic" onclick={() => todo.clearDone()} title={t('todo.clearDone')} aria-label={t('todo.clearDone')}><Icon name="trash" size={11} /></button>
      {/if}
    </div>
    {#if todo.showDone}
      <div class="list" role="list">
        {#each todo.done as x (x.title)}
          {@render row(x)}
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#snippet row(x: Todo)}
  <div class="item" class:done={x.done} role="listitem">
    <input type="checkbox" checked={x.done} onchange={() => todo.toggle(x)} aria-label={x.title} />
    {#if x.source}
      <button class="label link" onclick={() => openSource(x)} title={x.source}>
        <span class="title">{x.title}</span>
        <span class="src">{sourceLabel(x.source)}</span>
      </button>
    {:else}
      <span class="label"><span class="title">{x.title}</span></span>
    {/if}
    <button class="del" onclick={() => todo.remove(x)} title={t('todo.remove')} aria-label={t('todo.remove')}><Icon name="x" size={11} /></button>
  </div>
{/snippet}

<style>
  .todo {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 10px;
    min-height: 100%;
    border-radius: 10px;
  }
  .todo.hit {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .grow {
    flex: 1;
  }
  .wiki-pick {
    position: relative;
  }
  .wiki {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  .wiki:hover {
    background: color-mix(in srgb, var(--fg) 6%, transparent);
    color: var(--fg);
  }
  .menu {
    position: absolute;
    z-index: 20;
    top: calc(100% + 4px);
    left: 0;
    min-width: 180px;
    padding: 4px;
    border-radius: 9px;
    background: var(--bg-elev);
    box-shadow: 0 0 0 1px var(--line), 0 8px 24px rgba(0, 0, 0, 0.18);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 8px;
    border-radius: 6px;
    font-size: 12.5px;
    text-align: left;
    color: var(--fg);
  }
  .menu button:hover {
    background: color-mix(in srgb, var(--fg) 7%, transparent);
  }
  .menu button.on {
    font-weight: 600;
  }
  .menu hr {
    width: 100%;
    margin: 4px 0;
    border: none;
    border-top: 1px solid var(--line);
  }
  .ic {
    display: inline-flex;
    padding: 4px;
    border-radius: 6px;
    color: var(--fg-faint);
  }
  .ic:hover {
    background: color-mix(in srgb, var(--fg) 7%, transparent);
    color: var(--fg);
  }
  .ic.spin :global(svg) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .new {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px 9px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--fg) 5%, transparent);
    color: var(--fg-faint);
  }
  .new input {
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
  .item {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 6px 6px 6px 8px;
    border-radius: 8px;
  }
  .item:hover {
    background: color-mix(in srgb, var(--fg) 4%, transparent);
  }
  .item input {
    flex: none;
    margin: 2px 0 0;
    accent-color: var(--accent);
  }
  .label {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 13px;
    line-height: 1.3;
    text-align: left;
    color: var(--fg);
  }
  .title {
    overflow-wrap: anywhere;
  }
  .link .title {
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent) 45%, transparent);
    text-underline-offset: 2px;
  }
  .link:hover .title {
    color: var(--accent);
  }
  .src {
    font-size: 11px;
    color: var(--fg-faint);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item.done .title {
    color: var(--fg-faint);
    text-decoration: line-through;
  }
  .del {
    flex: none;
    display: inline-flex;
    padding: 3px;
    border-radius: 5px;
    color: var(--fg-faint);
    opacity: 0;
  }
  .item:hover .del {
    opacity: 1;
  }
  .del:hover {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
  }
  .donehead {
    display: flex;
    align-items: center;
    margin-top: 6px;
  }
  .fold {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--fg-faint);
    text-align: left;
  }
</style>
