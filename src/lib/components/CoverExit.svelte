<script lang="ts">
  /**
   * While brausa covers the screen (opened from the menu-bar icon), a cat sits at
   * the top middle of the window: the mouse on it ends covering, and files
   * dragged onto it go along, so they can be dropped wherever they belong.
   */
  import { fly } from 'svelte/transition';
  import { app } from '../state/app.svelte';
  import { drag } from '../state/drag.svelte';
  import { t } from '../i18n/index.svelte';

  let timer: ReturnType<typeof setTimeout> | null = null;
  function enter() {
    // A short pause, so passing over it on the way to the toolbar does not count.
    if (drag.active) return;
    timer = setTimeout(() => void app.backend.uncover(), 250);
  }
  function leave() {
    if (timer) clearTimeout(timer);
    timer = null;
  }
</script>

{#if app.covering}
  <button
    class="cover-exit"
    data-cover-exit
    title={t('app.coverExit')}
    aria-label={t('app.coverExit')}
    onpointerenter={enter}
    onpointerleave={leave}
    onclick={() => void app.backend.uncover()}
    transition:fly={{ y: -10, duration: 160 }}
  >
    <svg viewBox="0 0 44 44" width="26" height="26" aria-hidden="true">
      <rect x="2" y="4" width="40" height="36" rx="5" fill="#f4f4f2" stroke="#0b0b0c" stroke-width="2.4" />
      <clipPath id="ce"><rect x="3.2" y="5.2" width="37.6" height="33.6" rx="3.4" /></clipPath>
      <g clip-path="url(#ce)" transform="translate(2.5 6.5) scale(0.39)">
        <path d="M16 95 C15 54 19 45 25 40 L21 15 L39 29 C46 27 54 27 61 29 L79 15 L75 40 C81 45 85 54 84 95 Z" fill="#0b0b0c" />
        <path d="M25 50 C30 41 42 41 47 49 C42 57 30 57 25 50 Z M53 50 C58 41 70 41 75 49 C70 57 58 57 53 50 Z" fill="#f4f1e6" />
        <ellipse cx="37" cy="49.5" rx="2.2" ry="6.2" fill="#0b0b0c" /><ellipse cx="65" cy="49.5" rx="2.2" ry="6.2" fill="#0b0b0c" />
      </g>
    </svg>
  </button>
{/if}

<style>
  .cover-exit {
    position: fixed;
    top: 0;
    left: 50%;
    z-index: 200;
    display: grid;
    place-items: center;
    width: 64px;
    height: 34px;
    transform: translateX(-50%);
    border-radius: 0 0 14px 14px;
    background: color-mix(in srgb, var(--bg-elev) 88%, transparent);
    box-shadow:
      0 4px 14px rgba(0, 0, 0, 0.18),
      0 0 0 1px var(--line);
  }
  .cover-exit:hover,
  :global(body.dragging) .cover-exit {
    background: var(--accent-soft);
  }
</style>
