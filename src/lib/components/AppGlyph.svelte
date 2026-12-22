<script lang="ts">
  /** brausa's sign for programs: the head of an adjustable spanner shaped like a "P", white on a deep blue tile. */
  let { size = 18 }: { size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" class="app-glyph">
  <defs>
    <linearGradient id="app-glyph-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#2f5fb3" />
      <stop offset="1" stop-color="#173a7a" />
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="22" height="22" rx="5.5" fill="url(#app-glyph-bg)" fill-opacity="0.55" />
  <mask id="app-glyph-jaw">
    <rect width="24" height="24" fill="#fff" />
    <!-- The jaw: a slot from the middle of the head out to the right. -->
    <path d="M13.6 7.15h7v3.1h-7a1.55 1.55 0 0 1 0-3.1z" fill="#000" />
    <!-- The adjusting screw: three grooves across the stem. -->
    <path d="M7.8 14.3h3.2M7.8 15.6h3.2M7.8 16.9h3.2" stroke="#000" stroke-width="0.5" />
  </mask>
  <g fill="#fff" mask="url(#app-glyph-jaw)">
    <!-- The spanner's head: the bowl of the P. -->
    <circle cx="12.9" cy="8.7" r="5.1" />
    <!-- The handle: the stem of the P. -->
    <path d="M7.8 8.7V18.9a1.6 1.6 0 0 0 3.2 0V8.7z" />
  </g>
</svg>

<style>
  .app-glyph {
    flex: none;
    display: block;
  }
</style>
