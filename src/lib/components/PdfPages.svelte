<script lang="ts">
  // PDF pages for the preview: rendered when they scroll into view, text selectable.
  import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
  import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
  import type { PDFDocumentProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';
  import './textlayer.css';
  import { app } from '../state/app.svelte';
  import { t } from '../i18n/index.svelte';
  import { cancelled as wasCancelled, openPdf, pageNote, pageSizes, pdfError } from '../core/pdfload';

  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

  let { path }: { path: string } = $props();

  let scroller = $state<HTMLElement>();
  let width = $state(800);
  let pdf = $state.raw<PDFDocumentProxy | null>(null);
  let sizes = $state<{ w: number; h: number }[]>([]);
  let error = $state('');

  $effect(() => {
    const p = path;
    let cancelled = false;
    pdf = null;
    sizes = [];
    error = '';
    (async () => {
      try {
        const data = new Uint8Array(await app.backend.fileData(p));
        const d = await openPdf(data);
        const s = await pageSizes(d);
        if (cancelled) return void d.destroy();
        sizes = s;
        pdf = d;
      } catch (e) {
        if (!cancelled) error = pdfError(e);
      }
    })();
    return () => {
      cancelled = true;
      pdf?.destroy();
    };
  });

  const scale = $derived(sizes.length ? Math.min(2, (width - 32) / Math.max(...sizes.map((s) => s.w))) : 1);

  function page(node: HTMLElement, args: { n: number; scale: number }) {
    let done = '';
    const io = new IntersectionObserver((es) => es.some((e) => e.isIntersecting) && void render(), { root: scroller, rootMargin: '800px 0px' });
    io.observe(node);
    async function render() {
      const key = `${args.n}@${args.scale}`;
      if (!pdf || done === key) return;
      done = key;
      let p;
      try {
        p = await pdf.getPage(args.n);
      } catch {
        return pageNote(node, t('pdf.pageFailed', { n: args.n }));
      }
      const vp = p.getViewport({ scale: args.scale });
      const dpr = window.devicePixelRatio || 1;
      const canvas = document.createElement('canvas');
      canvas.width = Math.floor(vp.width * dpr);
      canvas.height = Math.floor(vp.height * dpr);
      canvas.style.width = `${vp.width}px`;
      canvas.style.height = `${vp.height}px`;
      try {
        await p.render({ canvas, viewport: p.getViewport({ scale: args.scale * dpr }) }).promise;
      } catch (e) {
        // Drawn as far as it went: better part of a page than none.
        if (wasCancelled(e)) return;
      }
      const text = document.createElement('div');
      text.className = 'textLayer';
      node.replaceChildren(canvas, text);
      // Without selectable text the page still shows.
      await new pdfjs.TextLayer({ textContentSource: p.streamTextContent(), container: text, viewport: vp }).render().catch(() => {});
    }
    return {
      update(a: { n: number; scale: number }) {
        args = a;
        done = '';
        void render();
      },
      destroy: () => io.disconnect()
    };
  }
</script>

<div class="pdf" bind:this={scroller} bind:clientWidth={width}>
  {#if error}
    <p class="msg">{error === 'password' ? t('pdf.password') : error === 'invalid' ? t('pdf.invalid') : t('pdf.failed', { error })}</p>
    {#if error !== 'password'}<button class="btn" onclick={() => void app.repairPdf(path)}>{t('pdf.repair')}</button>{/if}
    <button class="btn" onclick={() => void app.backend.openDefault(path)}>{t('pdf.openDefault')}</button>
  {:else if !pdf}
    <p class="msg">{t('pdf.loading')}</p>
  {:else}
    {#each sizes as s, i (i)}
      <div class="page" style="width: {s.w * scale}px; height: {s.h * scale}px; --total-scale-factor: {scale}; --scale-round-x: 1px; --scale-round-y: 1px" use:page={{ n: i + 1, scale }}></div>
    {/each}
  {/if}
</div>

<style>
  .pdf {
    height: 100%;
    overflow: auto;
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }
  .page {
    position: relative;
    flex: none;
    background: #fff;
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.3);
  }
  .msg {
    color: #aaa;
  }
</style>
