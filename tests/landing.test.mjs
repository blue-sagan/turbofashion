import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const html = await readFile(new URL('../index.html', import.meta.url), 'utf8');

test('landing page includes the Turbo Fashions brand and primary shopping path', () => {
  assert.match(html, /TURBO\s*<\/span>/i);
  assert.match(html, /FASHIONS/i);
  assert.match(html, /Shop the collection/i);
  assert.match(html, /id="collections"/);
});

test('landing page exposes responsive navigation and an accessible cart control', () => {
  assert.match(html, /aria-label="Open menu"/);
  assert.match(html, /aria-label="Shopping bag"/);
  assert.match(html, /@media\s*\(max-width:\s*760px\)/);
});

test('featured product actions update a visible cart count', () => {
  assert.match(html, /data-add-to-cart/);
  assert.match(html, /cart-count/);
  assert.match(html, /localStorage/);
});
