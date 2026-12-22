import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const root = new URL('../', import.meta.url);
const read = path => readFile(new URL(path, root), 'utf8');

test('storefront declares the installable PWA manifest and service worker', async () => {
  const html = await read('index.html');
  assert.match(html, /rel="manifest" href="\/manifest\.webmanifest"/);
  assert.match(html, /serviceWorker\.register\('\/sw\.js'\)/);
});

test('manifest has a standalone install target and a valid app icon', async () => {
  const manifest = JSON.parse(await read('public/manifest.webmanifest'));
  assert.equal(manifest.name, 'TURBO FASHIONS');
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.start_url, '/app/');
  assert.ok(manifest.icons.some(icon => icon.src === '/icons/icon.svg'));
});

test('service worker never caches API requests or non-GET requests', async () => {
  const sw = await read('public/sw.js');
  assert.match(sw, /r\.method!=='GET'/);
  assert.match(sw, /u\.pathname\.startsWith\('\/api\/'\)/);
});

test('brand styles do not contain the prohibited navy colour', async () => {
  const [html, css, appCss, manifest, icon] = await Promise.all([
    read('index.html'), read('public/app/app.css'), read('public/app/app.css'),
    read('public/manifest.webmanifest'), read('public/icons/icon.svg')
  ]);
  const all = [html, css, appCss, manifest, icon].join('\n').toLowerCase();
  assert.equal(all.includes('#0b1b35'), false);
});
