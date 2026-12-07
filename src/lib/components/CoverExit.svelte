<script lang="ts">
  /**
   * While brausa covers the screen (opened from the menu-bar icon), a cat sits in the
   * toolbar between the search and the view buttons: a click on it ends covering. Files
   * dragged onto it go along (no click needed while holding something), so they can be
   * dropped wherever they belong.
   */
  import { scale } from 'svelte/transition';
  import { app } from '../state/app.svelte';
  import { t } from '../i18n/index.svelte';
</script>

{#if app.covering}
  <button
    class="cover-exit"
    data-cover-exit
    title={t('app.coverExit')}
    aria-label={t('app.coverExit')}
    onclick={() => void app.backend.uncover()}
    transition:scale={{ start: 0.6, duration: 160 }}
  >
    <!-- The cat drawn in screen coordinates (no transform under the clip, which broke it before). -->
    <svg viewBox="0 0 44 44" width="24" height="24" aria-hidden="true">
      <defs>
        <clipPath id="cover-exit-screen"><rect x="3.2" y="5.2" width="37.6" height="33.6" rx="3.4" /></clipPath>
      </defs>
      <rect x="2" y="4" width="40" height="36" rx="5" fill="#f4f4f2" />
      <g clip-path="url(#cover-exit-screen)">
        <g transform="translate(2.5 6.5) scale(0.39)">
          <path d="M16 95 C15 54 19 45 25 40 L21 15 L39 29 C46 27 54 27 61 29 L79 15 L75 40 C81 45 85 54 84 95 Z" fill="#0b0b0c" />
          <path d="M25 50 C30 41 42 41 47 49 C42 57 30 57 25 50 Z M53 50 C58 41 70 41 75 49 C70 57 58 57 53 50 Z" fill="#f4f1e6" />
          <ellipse cx="37" cy="49.5" rx="2.2" ry="6.2" fill="#0b0b0c" />
          <ellipse cx="65" cy="49.5" rx="2.2" ry="6.2" fill="#0b0b0c" />
        </g>
      </g>
      <rect x="2" y="4" width="40" height="36" rx="5" fill="none" stroke="#0b0b0c" stroke-width="2.4" />
    </svg>
  </button>
{/if}

<style>
  .cover-exit {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 30px;
    border-radius: 8px;
    cursor: pointer;
  }
  .cover-exit:hover {
    background: var(--bg-sunken);
  }
  :global(body.dragging) .cover-exit {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
</style>
