/**
 * Opening a PDF tolerantly: pdf.js gets its helper files (character maps for Asian
 * and other non-Latin fonts, the 14 standard fonts, the decoders for JPEG 2000 and
 * JBIG2 images, colour profiles; served under /pdfjs/, see vite.config.ts) and
 * goes on past broken parts instead of giving up. A page that cannot be measured
 * gets the size of its neighbours.
 */
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import type { PDFDocumentProxy } from 'pdfjs-dist/legacy/build/pdf.mjs';

const base = () => new URL('pdfjs/', document.baseURI).href;

export function openPdf(data: Uint8Array, password?: string) {
  return pdfjs.getDocument({
    data,
    password,
    cMapUrl: base() + 'cmaps/',
    cMapPacked: true,
    standardFontDataUrl: base() + 'standard_fonts/',
    wasmUrl: base() + 'wasm/',
    iccUrl: base() + 'iccs/',
    useSystemFonts: true,
    stopAtErrors: false
  }).promise;
}

/** Sizes of all pages at scale 1; a page that fails takes the size of the one before (A4 at first). */
export async function pageSizes(d: PDFDocumentProxy): Promise<{ w: number; h: number }[]> {
  const out: { w: number; h: number }[] = [];
  for (let i = 1; i <= d.numPages; i++) {
    try {
      const v = (await d.getPage(i)).getViewport({ scale: 1 });
      out.push({ w: v.width || 595, h: v.height || 842 });
    } catch {
      out.push(out[out.length - 1] ?? { w: 595, h: 842 });
    }
  }
  return out;
}

/** Why a PDF does not open at all, for the message: 'password', 'invalid' or the error's text. */
export function pdfError(e: unknown): string {
  const name = (e as { name?: string })?.name;
  if (name === 'PasswordException') return 'password';
  if (name === 'InvalidPDFException') return 'invalid';
  return String(e).replace(/^Error: /, '');
}

/** A render that stopped because a newer one began (not an error). */
export const cancelled = (e: unknown) => (e as { name?: string })?.name === 'RenderingCancelledException';

/** In place of a page that cannot be drawn: a quiet note. */
export function pageNote(node: HTMLElement, text: string) {
  const p = document.createElement('p');
  p.className = 'page-note';
  p.textContent = text;
  p.style.cssText = 'position:absolute;inset:0;display:grid;place-items:center;margin:0;color:#999;font-size:13px';
  node.replaceChildren(p);
}
