import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const html = await readFile(new URL('../index.html', import.meta.url), 'utf8');

test('landing page includes the Turbo Fashions brand and primary shopping path', () => {
  assert.ok(html.includes('TURBO'));
  assert.ok(html.includes('FASHIONS'));
  assert.ok(html.includes('Shop the collection'));
  assert.ok(html.includes('id="collections"'));
});

test('landing page exposes responsive navigation and an accessible cart control', () => {
  assert.ok(html.includes('aria-label="Open menu"'));
  assert.ok(html.includes('aria-label="Shopping bag"'));
  assert.ok(html.includes('@media(max-width:760px)'));
});

test('featured product actions update a visible cart count', () => {
  assert.ok(html.includes('data-add-to-cart'));
  assert.ok(html.includes('cart-count'));
  assert.ok(html.includes('localStorage'));
});
