/**
 * Basic-catalog web checklist runner.
 *
 * Track A checks the whole catalog in the generated Tertium app.
 * Track B isolates the 10 controls that the old compiler blocked
 * and all 14 catalog functions against the pinned
 * @a2ui packages, including real Video/AudioPlayer playback from
 * browser-generated media. Results are printed and screenshotted; this file
 * is the reproducible test source referenced by results.md.
 *
 * On a clean checkout the scratch build does not exist yet, so the runner
 * invokes build-fixture.sh first. That script only writes under this folder.
 */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { access, mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
// Import Playwright only after the fixture build has installed the pinned dependencies.

const here = fileURLToPath(new URL('.', import.meta.url));
const checkout = join(here, '../../..');
const app = process.env.BC_APP ?? join(here, 'scratch/app');
const shots = join(here, 'screenshots');
const aPort = '4376';
const bPort = '4398';
const aOrigin = `http://127.0.0.1:${aPort}`;
const bOrigin = `http://127.0.0.1:${bPort}`;

/** Serve a directory with the pinned Vite and wait until it answers. */
async function serveStatic(root, port) {
  const child = spawn(process.execPath, [
    join(checkout, 'hosts/web/node_modules/vite/bin/vite.js'), 'preview', root,
    '--config', join(root, '.tertium/hosts/web/vite.config.mjs'),
    '--host', '127.0.0.1', '--port', port, '--strictPort',
  ], { stdio: 'inherit', detached: true });
  for (let attempt = 0; ; attempt++) {
    if (child.exitCode !== null) throw new Error(`vite preview failed for ${root}`);
    if (await fetch(`http://127.0.0.1:${port}`).then(r => r.ok, () => false)) return child;
    if (attempt > 100) throw new Error(`preview never answered: ${root}`);
    await new Promise(r => setTimeout(r, 100));
  }
}

/** Track B needs the dev server, not a preview build. */
async function serveDev(root, port) {
  const child = spawn(process.execPath, [
    join(checkout, 'hosts/web/node_modules/vite/bin/vite.js'), '--config', join(root, 'vite.config.mjs'),
    '--host', '127.0.0.1', '--port', port, '--strictPort',
  ], { stdio: 'inherit', detached: true });
  for (let attempt = 0; ; attempt++) {
    if (child.exitCode !== null) throw new Error(`vite dev failed for ${root}`);
    if (await fetch(`http://127.0.0.1:${port}`).then(r => r.ok, () => false)) return child;
    if (attempt > 100) throw new Error(`dev server never answered: ${root}`);
    await new Promise(r => setTimeout(r, 100));
  }
}

/** Take a full-page (or viewport) screenshot into the evidence folder. */
async function shot(page, name, fullPage = true) {
  await mkdir(shots, { recursive: true });
  await page.screenshot({ path: join(shots, name), fullPage, animations: 'disabled' });
}

/** Track A: the eight verified controls through the real Tertium session. */
async function tertiumTrack(browser) {
  const page = await browser.newPage({ viewport: { width: 1100, height: 900 } });
  const errors = [];
  page.on('pageerror', error => errors.push(error));
  await page.goto(aOrigin);

  // Text: initial render and a bound update after an action.
  await expect(page.getByText('Basic catalog controls', { exact: true })).toBeVisible();
  // Column: children stack vertically in order.
  const titleBox = await page.getByText('Basic catalog controls', { exact: true }).boundingBox();
  const initialBox = await page.getByText('Initial label', { exact: true }).boundingBox();
  assert.ok(titleBox.y < initialBox.y, 'Column must stack children vertically');
  const textDemo = page.getByText('Initial label', { exact: true });
  await expect(textDemo).toBeVisible();
  // Row: horizontal children.
  await expect(page.getByText('Row A', { exact: true })).toBeVisible();
  await expect(page.getByText('Row B', { exact: true })).toBeVisible();
  const left = await page.getByText('Row A', { exact: true }).boundingBox();
  const right = await page.getByText('Row B', { exact: true }).boundingBox();
  assert.ok(left.x < right.x && left.y === right.y, 'Row must lay out children horizontally');
  // List: repeated rows from the data model.
  await expect(page.getByText('First row', { exact: true })).toBeVisible();
  await expect(page.getByText('Second row', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Remove' })).toHaveCount(2);
  await shot(page, 'tertium-controls-initial.png');

  // TextField edit and binding, CheckBox toggle and binding, ChoicePicker selection.
  const name = page.getByRole('textbox', { name: 'Name' });
  await expect(name).toHaveValue('Ada');
  await name.fill('Grace');
  const subscribe = page.getByRole('checkbox', { name: 'Subscribe' });
  await expect(subscribe).not.toBeChecked();
  await subscribe.check();
  await expect(subscribe).toBeChecked();
  const small = page.getByRole('radio', { name: 'Small' });
  const large = page.getByRole('radio', { name: 'Large' });
  await expect(small).toBeChecked();
  await large.check();
  await expect(large).toBeChecked();

  // Button: event payload reaches the handler; bound text changes.
  await page.getByRole('button', { name: 'Submit' }).click();
  await expect(page.getByText('Submitted: Grace', { exact: true })).toBeVisible();
  await expect(page.getByText('subscribe=true size=["l"]', { exact: true })).toBeVisible();
  await shot(page, 'tertium-controls-after-update.png');

  // List row action: removes exactly the row whose id was sent.
  await page.getByRole('button', { name: 'Remove' }).first().click();
  await expect(page.getByText('First row', { exact: true })).toHaveCount(0);
  await expect(page.getByText('Second row', { exact: true })).toBeVisible();
  await expect(page.getByText('Removed r1', { exact: true })).toBeVisible();

  // Verify the other ten controls and fourteen functions through the generated host.
  await page.context().route('https://example.com/**', route => route.fulfill({ body: 'Local test' }));
  for (const file of ['pattern.png', 'pattern.mp4', 'tone.m4a']) {
    await page.route(`http://127.0.0.1:4399/${file}`, route => route.fulfill({ path: join(here, '../media', file) }));
  }
  await page.goto(`${aOrigin}/catalog`);
  await expect(page.getByText('Fixed second', { exact: true })).toBeVisible();
  await page.getByRole('radio', { name: 'Large' }).check();
  await page.getByRole('checkbox', { name: 'Active' }).check();
  await page.getByRole('slider').fill('70');
  await page.locator('input[type=date]').fill('2026-03-17');
  await page.getByRole('button', { name: 'Read values' }).click();
  await expect(page.getByText('b true 70 2026-03-17', { exact: true })).toBeVisible();
  await page.getByText('Show modal', { exact: true }).click();
  await expect(page.getByText('Modal body', { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByText('Modal body', { exact: true })).toBeHidden();
  await shot(page, 'generated-inputs.png');

  await page.getByRole('tab', { name: 'Checks' }).click();
  for (const label of ['1,234.50', '$3.00', '2025-01-15', 'items', 'Name: ABC']) {
    await expect(page.getByText(label, { exact: true })).toBeVisible();
  }
  const code = page.getByRole('textbox', { name: 'Code' });
  for (const [value, error] of [['', 'Required'], ['abc', 'Use uppercase'], ['A', 'Use two to four characters']]) {
    await code.fill(value);
    await code.blur();
    await expect(page.getByText(error, { exact: true })).toBeVisible();
  }
  await code.fill('XYZ');
  await page.getByRole('textbox', { name: 'Email' }).fill('invalid');
  await page.getByRole('button', { name: 'German' }).click();
  await expect(page.getByText('Invalid email', { exact: true })).toBeVisible();
  await expect(page.getByText('Logic failed', { exact: true })).toHaveCount(0);
  await expect(page.getByText('1.234,50', { exact: true })).toBeVisible();
  await expect(code).toHaveValue('XYZ');
  await shot(page, 'generated-functions.png');
  const opened = page.context().waitForEvent('page', { timeout: 5000 });
  await page.getByRole('button', { name: 'Visit site' }).click();
  const tab = await opened;
  await expect(tab).toHaveURL('https://example.com/basic-catalog-probe');
  await tab.close();

  // The numeric rule reads the slider from a different tab.
  await page.getByRole('tab', { name: 'Inputs' }).click();
  await page.getByRole('slider').fill('0');
  await page.getByRole('tab', { name: 'Checks' }).click();
  await code.focus();
  await code.blur();
  await expect(page.getByText('Raise level', { exact: true })).toBeVisible();

  await page.getByRole('tab', { name: 'Media' }).click();
  const bars = page.getByAltText('Color bars');
  await expect.poll(() => bars.evaluate(image => image.naturalWidth)).toBe(128);
  const icon = page.locator('.a2ui-icon');
  await expect(icon).toBeVisible();
  assert.ok(await icon.evaluate(async element => {
    // A loaded icon font must collapse the literal 'star' to one glyph.
    const font = getComputedStyle(element).fontSize;
    const faces = await document.fonts.load(`${font} "Material Icons"`, 'star');
    return faces.length > 0 && element.getBoundingClientRect().width <= parseFloat(font) * 1.1;
  }));
  for (const tag of ['video', 'audio']) {
    const media = page.locator(tag);
    await media.evaluate(element => element.play());
    await expect.poll(() => media.evaluate(element => element.currentTime)).toBeGreaterThan(0.1);
  }
  await shot(page, 'generated-media.png');
  assert.deepEqual(errors, [], 'fixture app must not raise page errors');
  await page.close();
}

/** Track B: independent upstream renderer checks without the Tertium bridge. */
async function upstreamTrack(browser) {
  const context = await browser.newContext({ viewport: { width: 1100, height: 1400 } });
  // openUrl must reach a safe intercepted destination, never the live network.
  let opened = null;
  await context.route('https://example.com/**', route => {
    opened = route.request().url();
    return route.fulfill({ status: 200, contentType: 'text/html', body: '<title>Intercepted</title><p>safe destination</p>' });
  });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error));
  await page.goto(bOrigin);

  // The probe reports rejection instead of rendering a silent empty page.
  await expect(page.locator('[data-probe-error]')).toHaveCount(0);
  await expect(page.getByText('Upstream probe: unsupported controls and functions')).toBeVisible();

  // Image: local media loads.
  const image = page.getByAltText('Probe image');
  await expect(image).toBeVisible();
  assert.ok(await image.evaluate(node => node.complete && node.naturalWidth > 0), 'probe image must load');
  // Icon: named glyph renders (Material Icons font ligature, not svg).
  assert.ok(await page.locator('.a2ui-icon, [class*="material-icons"]').count() > 0, 'icon must render a named glyph element');
  // Video and AudioPlayer: elements render, then prove real playback. The
  // probe page records a canvas animation and an oscillator with
  // MediaRecorder at load time, so both players receive small local media.
  const video = page.locator('video');
  const audio = page.locator('audio');
  await expect(video).toHaveCount(1);
  await expect(audio).toHaveCount(1);
  // Headless autoplay needs the policy flag set at launch; nudge both players
  // as well so the assertion does not depend on implicit autoplay.
  await page.evaluate(() => {
    for (const media of [document.querySelector('video'), document.querySelector('audio')]) {
      if (media && media.paused) media.play().catch(() => {});
    }
  });
  // currentTime must actually advance on both players, and neither may report
  // a media error (broken source, codec, or sanitizer rejection).
  await expect
    .poll(async () => video.evaluate(node => node.currentTime), { timeout: 20000 })
    .toBeGreaterThan(0.1);
  await expect
    .poll(async () => audio.evaluate(node => node.currentTime), { timeout: 20000 })
    .toBeGreaterThan(0.1);
  assert.ok(await video.evaluate(node => node.error === null), 'video must not report a media error');
  assert.ok(await audio.evaluate(node => node.error === null), 'audio must not report a media error');
  // Card: nested child.
  await expect(page.getByText('Card child text', { exact: true })).toBeVisible();
  // Divider: visible separation element.
  assert.ok(await page.locator('hr, [role="separator"]').count() > 0, 'divider must render');
  // Tabs: switch active content.
  await expect(page.getByText('Tab A content', { exact: true })).toBeVisible();
  await page.getByRole('tab', { name: 'Tab two' }).or(page.getByText('Tab two', { exact: true })).first().click();
  await expect(page.getByText('Tab B content', { exact: true })).toBeVisible();
  await shot(page, 'probe-tabs-and-controls.png');

  // Slider: range and binding.
  const slider = page.locator('input[type="range"]');
  await expect(slider).toHaveCount(1);
  await expect(slider).toHaveValue('40');
  await slider.fill('70');
  await expect(slider).toHaveValue('70');
  // DateTimeInput: date/time selection inputs present and bound from the model.
  const dateInput = page.locator('input[type="date"], input[type="datetime-local"], input[type="time"]').first();
  await expect(dateInput).toBeVisible();
  const dtiValue = await dateInput.inputValue();
  assert.ok(dtiValue.startsWith('2025-01-15'), `DateTimeInput must show the bound date, got ${dtiValue}`);

  // Functions: formatString, formatNumber, formatCurrency, formatDate, pluralize, and, or, not.
  await expect(page.getByText('Count: 3', { exact: true })).toBeVisible(); // formatString
  assert.ok(await page.getByText('3.0', { exact: true }).count() > 0, 'formatNumber result');
  assert.ok(await page.getByText('$3.00', { exact: true }).count() > 0, 'formatCurrency result');
  assert.ok(await page.getByText('2025-01-15', { exact: true }).count() > 0, 'formatDate result');
  // pluralize returns the category string only: 'items' for 3, 'item' for 1.
  assert.ok(await page.getByText('items', { exact: true }).count() > 0, 'pluralize other category');
  assert.ok(await page.getByText('item', { exact: true }).count() > 0, 'pluralize one category');
  // One result must not stand in for all three logical functions.
  await expect(page.getByText('true', { exact: true })).toHaveCount(3);

  // Validation functions through @checks: required, regex, numeric, length, email.
  const alpha = page.getByRole('textbox', { name: 'Alpha' });
  await alpha.fill('');
  await alpha.blur();
  await expect(page.getByText('Alpha is required.', { exact: true })).toBeVisible();
  await alpha.fill('abc');
  await alpha.blur();
  await expect(page.getByText('Uppercase letters only.', { exact: true })).toBeVisible();
  await alpha.fill('ABC');
  await alpha.blur();
  await expect(page.getByText('Uppercase letters only.', { exact: true })).toHaveCount(0);

  const digits = page.getByLabel('Digits');
  await digits.fill('-1');
  await digits.blur();
  await expect(page.getByText('Digits must be numeric.', { exact: true })).toBeVisible();
  await digits.fill('12345');
  await digits.blur();
  await expect(page.getByText('Length must be 2 to 4.', { exact: true })).toBeVisible();
  await digits.fill('12');
  await digits.blur();
  await expect(page.getByText('Length must be 2 to 4.', { exact: true })).toHaveCount(0);

  const mail = page.getByLabel('Mail');
  await mail.fill('not-an-email');
  await mail.blur();
  await expect(page.getByText('Enter a valid email.', { exact: true })).toBeVisible();
  await mail.fill('user@example.com');
  await mail.blur();
  await expect(page.getByText('Enter a valid email.', { exact: true })).toHaveCount(0);

  // Modal: trigger opens, user dismissal closes.
  await page.getByRole('button', { name: 'Open modal' }).click();
  await expect(page.getByText('Modal content', { exact: true })).toBeVisible();
  await shot(page, 'probe-modal-open.png', false);
  await page.keyboard.press('Escape');
  await expect(page.getByText('Modal content', { exact: true })).toBeHidden();

  // openUrl: user gesture opens the intercepted HTTPS destination.
  const popupPromise = context.waitForEvent('page', { timeout: 5000 }).catch(() => null);
  await page.getByRole('button', { name: 'Open URL' }).click();
  const popup = await popupPromise;
  if (popup) await popup.waitForLoadState('domcontentloaded').catch(() => {});
  assert.equal(opened, 'https://example.com/basic-catalog-probe', 'openUrl must open the intercepted destination');
  await shot(page, 'probe-final.png');

  assert.deepEqual(errors, [], 'probe page must not raise page errors');
  await context.close();
}

// Track A needs the built fixture; assemble it from sources on a clean checkout.
try {
  await access(join(app, 'dist/web/index.html'));
} catch {
  const build = spawnSync('bash', [join(here, 'build-fixture.sh')], { stdio: 'inherit' });
  if (build.status !== 0) throw new Error('build-fixture.sh failed');
}

const { chromium, expect } = await import('@playwright/test');
const a = await serveStatic(join(app), aPort);
const b = await serveDev(join(here, 'probe'), bPort);
// The autoplay policy flag lets the probe's recorded players start unprompted.
const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required'] });
try {
  await tertiumTrack(browser);
  console.log('PASS track A: generated Tertium host (18 controls and 14 functions)');
  await upstreamTrack(browser);
  console.log('PASS track B: upstream probe (10 controls + 14 functions)');
} finally {
  await browser.close();
  for (const child of [a, b]) {
    if (child.exitCode === null && child.signalCode === null) {
      const exited = once(child, 'exit');
      process.kill(-child.pid, 'SIGTERM');
      await exited;
    }
  }
}