/** Exercise framework canvas and focus styles without an app or A2UI overrides. */
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { chromium, firefox, expect } from '@playwright/test';

const css = await readFile(new URL('../src/react/tertium.css', import.meta.url), 'utf8');

for (const engine of [chromium, firefox]) {
  const browser = await engine.launch();
  try {
    const page = await browser.newPage({ colorScheme: 'light' });
    await page.setContent(`<main class="tertium-web" data-tertium-mode="system"><div data-tertium-app tabindex="-1"><button>Continue</button></div></main>`);
    await page.addStyleTag({ content: css });
    const main = page.locator('main');
    const app = page.locator('[data-tertium-app]');
    const button = page.getByRole('button');

    // Route focus remains available to assistive technology without a page-sized ring.
    await app.focus();
    await expect(app).toBeFocused();
    await expect(app).toHaveCSS('outline-style', 'none');
    await page.keyboard.press('Tab');
    await expect(button).toBeFocused();
    await expect(button).toHaveCSS('outline-style', 'solid');
    await expect(button).toHaveCSS('outline-width', '2px');

    // Explicit appearance overrides the device; system appearance follows live changes.
    for (const mode of ['light', 'dark', 'system']) {
      await main.evaluate((node, value) => { node.dataset.tertiumMode = value; }, mode);
      for (const colorScheme of ['light', 'dark']) {
        await page.emulateMedia({ colorScheme });
        const effective = mode === 'system' ? colorScheme : mode;
        const colors = await page.evaluate(() => ({
          body: getComputedStyle(document.body).backgroundColor,
          main: getComputedStyle(document.querySelector('main')).backgroundColor,
        }));
        assert.equal(colors.body, colors.main, `${engine.name()}: ${mode}/${colorScheme} canvas`);
        await expect(main).toHaveCSS('color-scheme', mode === 'system' ? 'light dark' : effective);
        await expect(page.locator('html')).toHaveCSS('color-scheme', mode === 'system' ? 'light dark' : effective);
      }
    }
    assert.ok(await main.evaluate(node => node.getBoundingClientRect().height >= innerHeight));

    // Removing the host releases document styling; nesting it does not claim the page.
    await main.evaluate(node => {
      const wrapper = document.createElement('section');
      node.replaceWith(wrapper);
      wrapper.append(node);
    });
    await expect(page.locator('html')).toHaveCSS('color-scheme', 'normal');
    await expect(page.locator('body')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    await expect(page.locator('body')).toHaveCSS('margin', '8px');
    console.log(`Framework appearance passed (${engine.name()})`);
  } finally { await browser.close(); }
}
