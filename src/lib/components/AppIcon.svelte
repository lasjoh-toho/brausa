<script lang="ts">
  /** A program's icon: its own (from the core) or a drawn tile in a colour from its name, with the glyph of its function. */
  import { apps } from '../state/apps.svelte';

  let { path, name, size = 48, cat }: { path: string; name: string; size?: number; cat?: string } = $props();

  const src = $derived(apps.icon(path));
  let broken = $state(false);

  function hue(n: string) {
    let h = 0;
    for (const c of n) h = (h * 31 + c.charCodeAt(0)) % 360;
    return h;
  }

  /** Line glyphs per function (24px grid). */
  const GLYPH: Record<string, string> = {
    office: 'M5 4h14v16H5zM8 8h8M8 12h8M8 16h5',
    writing: 'M5 19h4L19 9l-4-4L5 15zM13 7l4 4',
    graphics: 'M12 3a9 9 0 1 0 0 18c1.2 0 1.6-.9 1.2-1.8-.5-1.1.2-2.2 1.4-2.2H17a4 4 0 0 0 4-4c0-5.5-4-10-9-10zM7.5 11.5h.01M10 7.5h.01M14.5 7.5h.01',
    media: 'M7 5l12 7-12 7z',
    web: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
    dev: 'M9 8l-4 4 4 4M15 8l4 4-4 4',
    utilities: 'M14 6a4 4 0 0 0-5 5l-5 5 3 3 5-5a4 4 0 0 0 5-5l-2 2-3-3z',
    learn: 'M3 9l9-5 9 5-9 5zM7 11v5c3 2 7 2 10 0v-5',
    games: 'M6 9h12a3 3 0 0 1 3 3l-1 5a2 2 0 0 1-3.5 1L15 16H9l-1.5 2A2 2 0 0 1 4 17l-1-5a3 3 0 0 1 3-3zM8 12v2M7 13h2M16 12.5h.01M18 13.5h.01',
    system: 'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1 7 17M17 7l2.1-2.1'
  };
  const glyph = $derived(GLYPH[cat ?? apps.list.find((a) => a.path === path)?.categories[0] ?? ''] ?? null);
  const h = $derived(hue(name));
</script>

{#if src && !broken}
  <img class="own" {src} alt="" width={size} height={size} draggable="false" onerror={() => (broken = true)} />
{:else}
  <span class="tile" style:--h={h} style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.42}px" style:border-radius="{size * 0.24}px">
    {#if glyph}
      <svg viewBox="0 0 24 24" width={size * 0.56} height={size * 0.56} fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d={glyph} /></svg>
      <b style:font-size="{size * 0.2}px">{name.slice(0, 1).toUpperCase()}</b>
    {:else}{name.slice(0, 1).toUpperCase()}{/if}
  </span>
{/if}

<style>
  .own {
    display: block;
    object-fit: contain;
    filter: drop-shadow(0 3px 6px rgba(0, 0, 0, 0.22));
  }
  .tile {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    background: linear-gradient(150deg, hsl(var(--h) 72% 62%), hsl(calc(var(--h) + 28) 66% 44%));
    color: #fff;
    font-weight: 650;
    box-shadow:
      0 4px 10px rgba(0, 0, 0, 0.2),
      inset 0 1px 0 rgba(255, 255, 255, 0.35);
  }
  .tile b {
    position: absolute;
    right: 12%;
    bottom: 8%;
    font-weight: 700;
    opacity: 0.85;
  }
</style>
