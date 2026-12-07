<script lang="ts">
  /** brausa's sign for programs: a blue tile with a white "A" of strokes (in the spirit of an app store). */
  let { size = 18 }: { size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" class="app-glyph">
  <defs>
    <linearGradient id="app-glyph-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#1cc4fb" />
      <stop offset="1" stop-color="#1b6ff0" />
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="22" height="22" rx="5.5" fill="url(#app-glyph-bg)" />
  <g fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round">
    <path d="M12.6 5.6 7.2 15.3" />
    <path d="M11.4 5.6l5.4 9.7" />
    <path d="M6 15.3h4.6M13.6 15.3H18" />
    <path d="M6.2 18.3l1-1.7M17.8 18.3l-1-1.7" />
  </g>
</svg>

<style>
  .app-glyph {
    flex: none;
    display: block;
  }
</style>
