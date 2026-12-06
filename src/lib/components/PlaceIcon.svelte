<script lang="ts">
  /** Coloured line icons for the places (favourites): a soft fill in the place's colour, lines on top. */
  import type { PlaceKind } from '../core/placekind';

  let { kind, hue, size = 18 }: { kind: PlaceKind; hue: number; size?: number } = $props();

  /** [filled shape, lines] per kind, on a 24px grid. */
  const ICONS: Record<PlaceKind, [string, string]> = {
    home: ['M4 10.5 12 4l8 6.5V20H4z', 'M4 10.5 12 4l8 6.5M6 9v11h12V9M10 20v-5h4v5'],
    desktop: ['M3 5h18v11H3z', 'M3 5h18v11H3zM9 20h6M12 16v4M6 8.5h5'],
    documents: ['M6 3h8l4 4v14H6z', 'M6 3h8l4 4v14H6zM14 3v4h4M9 11h6M9 14h6M9 17h4'],
    pictures: ['M3 5h18v14H3z', 'M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15.5 9.5a1.5 1.5 0 1 0 0-.01'],
    downloads: ['M4 15h16v5H4z', 'M12 3v11M7.5 9.5 12 14l4.5-4.5M4 15v5h16v-5M16.5 17.5h.01'],
    videos: ['M3 6h14v12H3z', 'M3 6h14v12H3zM17 10l4-2.5v9L17 14M8 9.5v5l4-2.5z'],
    music: ['M9 6l10-2.5v12.5', 'M9 18V6l10-2.5V16M9 18a3 3 0 1 1-3-3 3 3 0 0 1 3 3zM19 16a3 3 0 1 1-3-3 3 3 0 0 1 3 3zM9 9.5l10-2.5'],
    projects: ['M4 4h16v16H4z', 'M4 4h16v16H4zM8 8v8M12 8v5M16 8v10'],
    apps: ['M4 4h7v7H4zM13 13h7v7h-7z', 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z'],
    cloud: ['M7 18a4 4 0 0 1-.6-8A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z', 'M7 18a4 4 0 0 1-.6-8A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9z'],
    drive: ['M3 13h18v6H3z', 'M3 13h18v6H3zM5 13l2-8h10l2 8M17 16h.01M14 16h.01'],
    folder: ['M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 10h18']
  };
  const icon = $derived(ICONS[kind] ?? ICONS.folder);
</script>

<svg class="pi" width={size} height={size} viewBox="0 0 24 24" style:--h={hue} aria-hidden="true">
  <path class="f" d={icon[0]} />
  <path class="l" d={icon[1]} />
</svg>

<style>
  .pi {
    flex: none;
  }
  .f {
    fill: hsl(var(--h) var(--icon-s) var(--icon-l) / 0.2);
    stroke: none;
  }
  .l {
    fill: none;
    stroke: hsl(var(--h) var(--icon-s) var(--icon-l));
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
