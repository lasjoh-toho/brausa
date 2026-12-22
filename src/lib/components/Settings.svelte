<script lang="ts">
  /** The settings, shown in the sidebar in place of the web or the machine: interface language, theme, hidden file formats and updates. */
  import { i18n, LANGS, systemLang, t, type LangChoice } from '../i18n/index.svelte';
  import { app } from '../state/app.svelte';
  import { parseExtList } from '../core/views';
  import { updates } from '../state/updates.svelte';
  import Icon from './Icon.svelte';
  import { theme, THEMES, type ThemeChoice } from '../state/theme.svelte';
  import { web } from '../state/web.svelte';

  /** Minutes after which tabs not shown go to sleep (0: never). */
  const sleepOptions = [0, 5, 10, 20, 30, 60];
  const hiddenSites = $derived(Object.entries(web.hidden).filter(([, r]) => r.length).sort(([a], [b]) => a.localeCompare(b)));

  let { onclose }: { onclose: () => void } = $props();
  const sys = LANGS.find((l) => l.key === systemLang())?.label ?? 'English';
</script>

<!-- Escape inside the settings: back to the side shown before. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="settings" role="region" aria-label={t('settings.title')} onkeydown={(e) => e.key === 'Escape' && onclose()}>
  <h3>{t('settings.title')}</h3>

  <label class="row">
    <span>{t('settings.language')}</span>
    <select value={i18n.choice} onchange={(e) => i18n.set(e.currentTarget.value as LangChoice)}>
      <option value="system">{t('settings.system', { lang: sys })}</option>
      {#each LANGS as l (l.key)}<option value={l.key}>{l.label}</option>{/each}
    </select>
  </label>

  <label class="row">
    <span>{t('settings.theme')}</span>
    <select value={theme.choice} onchange={(e) => theme.set(e.currentTarget.value as ThemeChoice)}>
      {#each THEMES as k (k)}<option value={k}>{t('settings.theme.' + k)}</option>{/each}
    </select>
  </label>
  <div class="themes">
    {#each THEMES as k (k)}
      <button class="sw {k}" class:on={theme.choice === k} title={t('settings.theme.' + k)} aria-label={t('settings.theme.' + k)} onclick={() => theme.set(k)}><i></i><i></i><i></i></button>
    {/each}
  </div>

  <div class="sep"></div>
  <div class="row head"><span>{t('settings.hiddenFormats')}</span></div>
  <input
    class="exts"
    type="text"
    spellcheck="false"
    placeholder={t('settings.hiddenPlaceholder')}
    title={t('settings.hiddenHint')}
    value={app.hiddenExts.map((x) => '.' + x).join(', ')}
    onchange={(e) => {
      app.setHiddenExts(parseExtList(e.currentTarget.value));
      e.currentTarget.value = app.hiddenExts.map((x) => '.' + x).join(', ');
    }}
  />

  <div class="sep"></div>
  <!-- The web side (ideas from the Search browser). -->
  <div class="row head"><span>{t('settings.web')}</span></div>
  <label class="check">
    <input type="checkbox" checked={web.adblock} onchange={(e) => web.setAdblock(e.currentTarget.checked)} />
    {t('webpane.adblock')}
  </label>
  <label class="row">
    <span>{t('webpane.sleepAfter')}</span>
    <select value={web.sleepMinutes} onchange={(e) => web.setSleepMinutes(Number(e.currentTarget.value))}>
      {#each sleepOptions as m (m)}<option value={m}>{m ? t('webpane.minutes', { n: m }) : t('webpane.never')}</option>{/each}
    </select>
  </label>
  <div class="row sub"><span>{t('settings.hiddenOnSites')}</span></div>
  {#each hiddenSites as [site, rules] (site)}
    <div class="site">
      <span class="host" title={rules.join('\n')}>{site}</span>
      <span class="ver">{rules.length}</span>
      <button title={t('settings.showAgain')} aria-label={t('settings.showAgain')} onclick={() => web.showHiddenOn(site)}><Icon name="x" size={11} /></button>
    </div>
  {:else}
    <p class="none">{t('settings.nothingHidden')}</p>
  {/each}

  <div class="sep"></div>
  <div class="row head">
    <span>{t('settings.updates')}</span>
    {#if updates.version}<span class="ver">{t('settings.version', { version: updates.version })}</span>{/if}
  </div>
  <label class="check">
    <input type="checkbox" checked={updates.auto} onchange={(e) => updates.setAuto(e.currentTarget.checked)} />
    {t('settings.auto')}
  </label>
  <div class="row">
    {#if updates.progress !== null}
      <span class="progress"><i style:width="{Math.round(updates.progress * 100)}%"></i></span>
      <span class="ver">{t('updates.installing')}</span>
    {:else if updates.available}
      <button class="btn primary" onclick={() => updates.install()}><Icon name="sync" size={13} /> {t('updates.install')} {updates.available.version}</button>
    {:else}
      <button class="btn" disabled={updates.checking} onclick={() => updates.check()}>
        <Icon name="sync" size={13} />
        {updates.checking ? t('settings.checking') : t('settings.check')}
      </button>
    {/if}
  </div>
</div>

<style>
  .settings {
    padding: 10px 12px 14px;
    font-size: 13px;
  }
  h3 {
    margin: 0 0 10px;
    font-size: 13px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin: 6px 0;
  }
  .row.head {
    font-weight: 600;
  }
  select {
    min-width: 0;
    max-width: 60%;
    padding: 4px 6px;
    border-radius: 6px;
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: 12px;
  }
  .exts {
    width: 100%;
    box-sizing: border-box;
    padding: 4px 6px;
    border-radius: 6px;
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: 12px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .row.sub {
    margin-top: 10px;
    font-size: 12px;
    color: var(--fg-muted);
  }
  .site {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0 2px 2px;
    font-size: 12px;
  }
  .host {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .site button {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 5px;
    color: var(--fg-faint);
  }
  .site button:hover {
    background: var(--bg-sunken);
    color: var(--fg);
  }
  .none {
    margin: 2px 0 0 2px;
    font-size: 12px;
    color: var(--fg-faint);
  }
  .ver {
    font-size: 11px;
    font-weight: 400;
    color: var(--fg-faint);
  }
  .themes {
    display: flex;
    gap: 8px;
    margin: 4px 0 2px;
  }
  .sw {
    flex: 1;
    display: flex;
    height: 30px;
    border-radius: 7px;
    overflow: hidden;
    box-shadow: 0 0 0 1px var(--line);
  }
  .sw.on {
    box-shadow: 0 0 0 2px var(--accent);
  }
  .sw i {
    flex: 1;
  }
  .sw.light i:nth-child(1) { background: #f2f2f0; }
  .sw.light i:nth-child(2) { background: #fbfbfa; }
  .sw.light i:nth-child(3) { background: #fff; }
  .sw.dark i:nth-child(1) { background: #0f0f0e; }
  .sw.dark i:nth-child(2) { background: #141413; }
  .sw.dark i:nth-child(3) { background: #1d1d1b; }
  .sw.night i:nth-child(1) { background: #262628; }
  .sw.night i:nth-child(2) { background: #303033; }
  .sw.night i:nth-child(3) { background: #3b3b3e radial-gradient(circle, #0b0b0c 1px, transparent 1.2px) 0 0 / 6px 6px; }
  .sw.system i:nth-child(1) { background: #f2f2f0; }
  .sw.system i:nth-child(2) { background: linear-gradient(90deg, #fbfbfa 50%, #141413 50%); }
  .sw.system i:nth-child(3) { background: #1d1d1b; }
  .sep {
    height: 1px;
    margin: 10px 0;
    background: var(--line);
  }
  .btn.primary {
    background: var(--accent);
    color: #fff;
    border-color: transparent;
  }
  .progress {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--bg-sunken);
    overflow: hidden;
  }
  .progress i {
    display: block;
    height: 100%;
    background: var(--accent);
  }
</style>
