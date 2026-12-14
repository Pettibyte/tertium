/** Exercise a built SPA on a simulated GitHub Pages project site, without Vite rewrites. */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { chromium, expect } from '@playwright/test';

// Pass the bundle directory, deployment directory, public route, and expected page text.
const [, , bundle, base, route, text, drawer] = process.argv;
const origin = 'https://example.github.io';
const root = origin + base;
const target = root + route.slice(1);
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  const fallback = await readFile(join(bundle, '404.html'));
  assert.deepEqual(fallback, await readFile(join(bundle, 'index.html')));
  await page.route('**/*', async request => {
    // Only the site root and real assets return 200. Deep links retain HTTP 404.
    const url = request.request().url();
    if (!url.startsWith(root)) return request.abort();
    const path = url.slice(root.length);
    if (!path) return request.fulfill({ path: join(bundle, 'index.html') });
    if (path.startsWith('assets/')) return request.fulfill({ path: join(bundle, path) });
    return request.fulfill({ status: 404, contentType: 'text/html', body: fallback });
  });
  for (const load of [() => page.goto(target), () => page.reload()]) {
    // A bad asset base or unstripped route prefix prevents the expected screen loading.
    assert.equal((await load()).status(), 404);
    await expect(page.getByText(text, { exact: true })).toBeVisible();
    await expect(page).toHaveURL(target);
  }
  if (drawer === '--drawer') {
    // Follow Home, then verify Back restores the original project-relative route.
    await page.locator('[aria-haspopup="dialog"]').first().click();
    const home = page.locator('nav a').first();
    await expect(home).toHaveJSProperty('href', root);
    await home.click();
    await expect(page).toHaveURL(root);
    await page.goBack();
    await expect(page).toHaveURL(target);
    await expect(page.getByText(text, { exact: true })).toBeVisible();
  }
} finally {
  await browser.close();
}
