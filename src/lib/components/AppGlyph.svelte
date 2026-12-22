<script lang="ts">
  /** brausa's sign for programs: the head of an adjustable spanner shaped like a "P" (closed counter, jaw as a notch up right), white on a deep blue tile. */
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
    <!-- The counter of the P stays closed, so it never reads as an "F". -->
    <circle cx="12.9" cy="8.7" r="2" fill="#000" />
    <!-- The jaw: a short notch in the head, up and to the right (not through to the counter). -->
    <rect x="16.4" y="7.65" width="3" height="2.1" rx="1.05" transform="rotate(-45 12.9 8.7)" fill="#000" />
    <rect x="17.5" y="7.65" width="3" height="2.1" transform="rotate(-45 12.9 8.7)" fill="#000" />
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
