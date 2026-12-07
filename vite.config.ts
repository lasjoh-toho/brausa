import { defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

/** pdf.js's helper files (character maps, standard fonts, image decoders, colour profiles) under
 *  /pdfjs/: without them many PDFs show errors or empty pages (see core/pdfload.ts). */
function pdfjsAssets(): Plugin {
  const root = join(__dirname, 'node_modules/pdfjs-dist');
  const dirs = ['cmaps', 'standard_fonts', 'wasm', 'iccs'];
  return {
    name: 'pdfjs-assets',
    configureServer(server) {
      server.middlewares.use('/pdfjs/', (req, res, next) => {
        const [dir, file] = decodeURIComponent((req.url ?? '').split('?')[0]).replace(/^\//, '').split('/');
        const f = dirs.includes(dir) && file && !file.includes('..') ? join(root, dir, file) : '';
        if (!f || !existsSync(f)) return next();
        if (f.endsWith('.wasm')) res.setHeader('Content-Type', 'application/wasm');
        res.end(readFileSync(f));
      });
    },
    generateBundle() {
      for (const dir of dirs)
        for (const file of readdirSync(join(root, dir)))
          if (!file.startsWith('LICENSE')) this.emitFile({ type: 'asset', fileName: `pdfjs/${dir}/${file}`, source: readFileSync(join(root, dir, file)) });
    }
  };
}

// Tauri expects a fixed port and must not have the console cleared.
export default defineConfig({
  plugins: [svelte(), pdfjsAssets()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ['VITE_', 'TAURI_'],
  build: { target: 'es2022', sourcemap: true },
  test: { include: ['src/**/*.test.ts'] }
});
