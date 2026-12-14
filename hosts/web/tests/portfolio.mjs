/** Build the portfolio from shared sources and exercise the generated app in Chromium and Firefox. */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, expect, firefox } from '@playwright/test';

const checkout = fileURLToPath(new URL('../../../', import.meta.url));
const cli = resolve(process.argv[2] ?? join(checkout, 'target/debug/ttm'));
const sample = join(checkout, 'samples/portfolio');
const screenshotDir = process.env.PORTFOLIO_SCREENSHOTS && resolve(process.env.PORTFOLIO_SCREENSHOTS);
const scratch = await mkdtemp(join(tmpdir(), 'tertium-portfolio-'));
const app = join(scratch, 'portfolio');
const web = '.tertium/hosts/web';
const port = process.env.PORTFOLIO_TEST_PORT ?? '4375';
const origin = `http://127.0.0.1:${port}`;
const run = (cwd, ...args) => execFileSync(cli, args, { cwd, stdio: 'inherit' });
const text = (page, value) => page.getByText(value, { exact: true });
const button = (page, name) => page.getByRole('button', { name, exact: true });
const note = (page, name = 'Note for your next portfolio review') => page.getByRole('textbox', { name, exact: true });
const grid = page => page.getByRole('group', { name: 'Holdings', exact: true });
const plot = page => page.locator('.tertium-performance-plot');
const line = page => plot(page).locator('polyline');

async function capture(page, name) {
  if (!screenshotDir) return;
  await mkdir(screenshotDir, { recursive: true });
  const engine = page.context().browser().browserType().name();
  await page.screenshot({ path: join(screenshotDir, `${engine}-${name}.png`), fullPage: true, animations: 'disabled' });
}

async function gridLayouts(page) {
  const table = grid(page).getByRole('table', { name: 'Holdings' });
  const cards = grid(page).getByRole('list');
  const open = button(page, 'Open holding: Harbor Bonds');
  const remove = button(page, 'Remove holding: Harbor Bonds');
  const resizeGrid = width => grid(page).evaluate((node, width) => { node.style.width = width; }, width);

  await expect(table.getByRole('columnheader')).toHaveText(['Units', 'Market value']);
  await expect(table.getByRole('rowheader')).toHaveText(['Northwind Index', 'Harbor Bonds']);
  await expect(table.getByRole('cell', { name: '1,234', exact: true })).toBeVisible();
  await capture(page, '01-wide-light');

  // Resize the grid, not the viewport. The focused action survives both transitions.
  await open.focus();
  await resizeGrid('380px');
  await expect(table).toHaveCount(0);
  await expect(cards.locator('.tertium-data-grid__row-label')).toHaveText(['Northwind Index', 'Harbor Bonds']);
  await expect(cards.locator('dt')).toHaveText(['Market value', 'Market value']);
  await expect(text(cards, '$84,506.25')).toBeVisible();
  await expect(text(cards, '1,234')).toHaveCount(0);
  await expect(open).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(remove).toBeFocused();
  await resizeGrid('');
  await expect(table).toBeVisible();
  await expect(remove).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(table.getByRole('rowheader')).toHaveText(['Northwind Index']);
  await expect(grid(page)).toBeFocused();

  for (const width of [1100, 390]) {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(origin);
    await expect(width === 390 ? cards : table).toBeVisible();
    if (width === 390) await capture(page, '02-narrow-light');
    await open.focus();
    await page.keyboard.press('Enter');
    await expect(page).toHaveURL(`${origin}/holdings/harbor-bonds`);
    await expect(text(page, 'Holding ID: harbor-bonds')).toBeVisible();
    await expect(text(page, 'Units: 275')).toBeVisible();
    await expect(text(page, 'Market value: $27,348.90')).toBeVisible();
    if (width === 390) await capture(page, '03-narrow-detail');
  }
  await button(page, 'Back to portfolio').click();
  await expect(cards).toBeVisible();
  await remove.focus();
  await page.keyboard.press('Enter');
  await expect(cards.locator('.tertium-data-grid__row-label')).toHaveText(['Northwind Index']);
  await expect(grid(page)).toBeFocused();
}

async function performance(page) {
  const initial = '5 observations. Closing value on 01/25/2025: $111,855.15';
  const late = '3 observations. Closing value on 01/25/2025: $111,855.15';
  const earlyDate = '01/02/2025: $102,450.00';
  await expect(text(page, initial)).toBeVisible();
  await expect(text(page, earlyDate)).toBeVisible();
  await expect(plot(page)).toBeVisible();
  await expect(plot(page)).toHaveAttribute('aria-hidden', 'true');
  assert.equal(await plot(page).evaluate(svg => svg.tabIndex), -1);
  await expect(line(page)).toHaveAttribute('points', /^(\S+ ){4}\S+$/);

  await button(page, 'January 12–31, 2025').focus();
  await page.keyboard.press('Enter');
  await expect(text(page, late)).toBeVisible();
  await expect(line(page)).toHaveAttribute('points', /^(\S+ ){2}\S+$/);
  await expect(text(page, earlyDate)).toHaveCount(0);
  const reading = '01/12/2025: $103,329.50';
  await expect(text(page, reading)).toBeVisible();
  assert.match(await page.locator('body').ariaSnapshot(), /01\/12\/2025: \$103,329\.50/);

  await page.keyboard.press('Tab');
  await expect(button(page, 'February 2025')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(text(page, 'No observations in this range.')).toBeVisible();
  await expect(plot(page)).toHaveCount(0);
  await expect(text(page, reading)).toHaveCount(0);
  await button(page, 'January 2025').focus();
  await page.keyboard.press('Enter');
  await expect(text(page, initial)).toBeVisible();
}

const colors = {
  light: ['rgb(48, 74, 145)', 'rgb(255, 246, 217)'],
  dark: ['rgb(189, 209, 255)', 'rgb(19, 40, 85)'],
};

function luminance(color) {
  const [r, g, b] = color.match(/\d+/g).map(value => Number(value) / 255)
    .map(s => s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

async function brand(primary, mode) {
  const [background, foreground] = colors[mode];
  await expect(primary).toHaveCSS('background-color', background);
  await expect(primary).toHaveCSS('color', foreground);
  const a = luminance(background), b = luminance(foreground);
  assert.ok((Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) >= 4.5);
  const { width, height } = await primary.boundingBox();
  assert.ok(width >= 44 && height >= 44, `Primary button is ${width} × ${height} CSS px`);
}

async function localeAndSystemTheme(page) {
  const field = note(page);
  const primary = button(page, 'Check note');
  await field.fill('draft');
  await primary.click();
  await expect(text(page, 'Enter at least six characters.')).toBeVisible();
  await brand(primary, 'light');

  await field.focus();
  await field.evaluate(input => input.setSelectionRange(1, 4));
  const original = await field.elementHandle();
  try {
    await page.emulateMedia({ colorScheme: 'dark' });
    await brand(primary, 'dark');
    await expect(field).toBeFocused();
    await expect(field).toHaveValue('draft');

    const german = page.getByLabel('Deutsch', { exact: true });
    await german.click();
    await expect(text(page, 'Portfolio')).toBeVisible();
    // Activate Apply without moving focus off the note, to detect remounts and caret changes.
    await field.focus();
    await button(page, 'Apply language').evaluate(node => node.click());
    const translated = note(page, 'Anmerkung für Ihre nächste Überprüfung des Wertpapierdepots');
    const error = text(page, 'Geben Sie mindestens sechs Zeichen ein.');
    await expect(error).toBeVisible();
    await expect(error.locator('xpath=ancestor-or-self::*[@aria-live="polite"][1]')).toHaveCount(1);
    await expect(error.locator('xpath=ancestor::*[@lang][1]')).toHaveAttribute('lang', 'de-DE');
    await expect(text(page, 'Enter at least six characters.')).toHaveCount(0);
    await expect(translated).toBeFocused();
    await expect(translated).toHaveValue('draft');
    assert.deepEqual(await translated.evaluate((input, before) => [input === before, input.selectionStart, input.selectionEnd], original), [true, 1, 4]);
    await expect(text(page, '84.506,25 $')).toBeVisible();
    await expect(text(page, '02.01.2025: 102.450,00 $')).toBeVisible();
    await expect(text(page, '5 Messwerte. Schlusswert am 25.01.2025: 111.855,15 $')).toBeVisible();
    await expect(button(page, 'Position aus der Liste entfernen: Northwind Index')).toBeVisible();
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));

    await page.keyboard.press('Tab');
    const translatedPrimary = button(page, 'Anmerkung prüfen');
    await expect(translatedPrimary).toBeFocused();
    assert.ok(await translatedPrimary.evaluate(node => {
      const style = getComputedStyle(node);
      return node.matches(':focus-visible') && ((style.outlineStyle !== 'none' && parseFloat(style.outlineWidth) > 0) || style.boxShadow !== 'none');
    }), 'the primary button must have a visible keyboard focus indicator');
    await capture(page, '04-narrow-german-dark-validation');
    await translated.fill('Review allocation');
    await translatedPrimary.click();
    await expect(text(page, 'Die Anmerkung ist zur Überprüfung bereit.')).toBeVisible();
  } finally { await original.dispose(); }
}

async function serve(test) {
  const child = spawn(process.execPath, [
    `${web}/node_modules/vite/bin/vite.js`, 'preview', web, '--config', `${web}/vite.config.mjs`,
    '--host', '127.0.0.1', '--port', port, '--strictPort',
  ], { cwd: app, stdio: 'inherit', detached: true });
  try {
    for (let attempt = 0; ; attempt++) {
      if (child.exitCode !== null || attempt === 100) throw new Error(`Preview failed: ${origin}`);
      if (await fetch(origin).then(response => response.ok, () => false)) break;
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    await test();
  } finally {
    if (child.exitCode === null && child.signalCode === null) {
      const exited = once(child, 'exit');
      process.kill(-child.pid, 'SIGTERM');
      await exited;
    }
  }
}

try {
  // Keep the starter's external Cargo paths; never change the generated host files.
  run(scratch, 'new', 'portfolio');
  for (const entry of ['app', 'src', 'controls', 'tertium.json']) await cp(join(sample, entry), join(app, entry), { recursive: true });
  const config = JSON.parse(await readFile(join(sample, 'tertium.json'), 'utf8'));
  for (const mode of ['system', 'light', 'dark']) {
    config.theme.mode = mode;
    await writeFile(join(app, 'tertium.json'), `${JSON.stringify(config, null, 2)}\n`);
    run(app, 'check');
    run(app, 'build', 'web');
    await serve(async () => {
      for (const engine of [chromium, firefox]) {
        const browser = await engine.launch();
        try {
          const page = await browser.newPage({ viewport: { width: 1100, height: 900 }, colorScheme: mode === 'light' ? 'dark' : 'light' });
          const errors = [];
          page.on('pageerror', error => errors.push(error));
          await page.goto(origin);
          if (mode === 'system') {
            await gridLayouts(page);
            await performance(page);
            await localeAndSystemTheme(page);
          } else {
            await brand(button(page, 'Check note'), mode);
          }
          assert.deepEqual(errors, []);
          console.log(`Generated portfolio ${mode} passed (${engine.name()} ${browser.version()})`);
        } finally { await browser.close(); }
      }
    });
  }
} finally { await rm(scratch, { recursive: true, force: true }); }
