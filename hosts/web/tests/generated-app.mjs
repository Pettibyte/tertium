/** Exercise the generated project outside the framework checkout. */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { cp, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { chromium, firefox } from '@playwright/test';

const cli = resolve(process.argv[2] ?? 'target/debug/ttm');
const scratch = await mkdtemp(join(tmpdir(), 'tertium-web-'));
const app = join(scratch, 'example');
const screenPath = join(app, 'app/index.t.json');
const run = (cwd, ...args) => execFileSync(cli, args, { cwd, stdio: 'inherit' });

async function serve(command, args, url, test) {
  const child = spawn(command, args, { cwd: app, stdio: 'inherit', detached: true });
  try {
    for (let n = 0; ; n++) {
      if (child.exitCode !== null || n === 200) throw new Error(`Server did not start: ${url}`);
      if (await fetch(url).then(r => r.ok, () => false)) break;
      await new Promise(resolve => setTimeout(resolve, 200));
    }
    await test();
  } finally {
    if (child.exitCode === null) process.kill(-child.pid, 'SIGTERM');
  }
}

async function inBrowser(engine, test) {
  const browser = await engine.launch();
  try {
    const context = await browser.newContext();
    const page = await context.newPage();
    page.setDefaultTimeout(6000);
    page.on('pageerror', error => console.error(error));
    await test(page);
  } finally { await browser.close(); }
}

try {
  run(scratch, 'new', 'example');
  // The same Rust package and screen exercise both generated hosts.
  const extension = fileURLToPath(new URL('../../../tests/extend-starter.py', import.meta.url));
  execFileSync('python3', [extension, app], {stdio: 'inherit'});
  const screen = JSON.parse(await readFile(screenPath, 'utf8'));
  run(app, 'check');
  run(app, 'build', 'web');
  const built = 'http://127.0.0.1:4373/';
  await serve('node', ['.tertium/hosts/web/node_modules/vite/bin/vite.js', 'preview', '.tertium/hosts/web', '--config', '.tertium/hosts/web/vite.config.mjs', '--host', '127.0.0.1', '--port', '4373', '--strictPort'], built, async () => {
    for (const engine of [chromium, firefox]) await inBrowser(engine, async page => {
      await page.goto(built);
      const reference = page.getByRole('textbox', {name: 'Reference code'});
      await reference.fill('AB');
      await page.getByRole('button', {name: 'Check code'}).click();
      await page.getByText('Enter at least three characters.').waitFor();
      await reference.press('End');
      await reference.press('C');
      await page.getByRole('button', {name: 'Check code'}).click();
      await page.getByText('Code accepted.').waitFor();
      await page.getByRole('button', {name: 'Rate'}).click();
      await page.getByText('Rated 4').waitFor();
      await page.getByText('Bound list row').waitFor();
      await page.getByRole('button', {name: 'Business'}).click();
      const tax = page.getByRole('textbox', {name: 'Tax ID'});
      const save = page.getByRole('button', {name: 'Save mode'});
      await save.click();
      await page.getByText('Enter a tax ID.').waitFor();
      await tax.fill('draft');
      await tax.focus();
      // Measure the content because the full-page canvas is at least one viewport tall.
      const content = page.locator('[data-tertium-app]');
      const height = await content.evaluate(node => node.offsetHeight);
      await page.getByRole('button', {name: 'Personal'}).evaluate(button => button.click());
      await tax.waitFor({state:'hidden'});
      assert.equal(await content.evaluate(node => node === document.activeElement), true);
      assert.ok((await content.evaluate(node => node.offsetHeight)) < height);
      assert.ok(!(await page.locator('main').ariaSnapshot()).includes('Tax ID'));
      await save.click();
      await page.getByText('Personal saved.').waitFor();
      await page.getByRole('button', {name: 'Business'}).click();
      assert.equal(await tax.inputValue(), 'draft');
      await save.click();
      await page.getByText('Business saved.').waitFor();
      // Startup labels and appearance reach the shell without a page action.
      const shell = page.locator('[data-tertium-shell]');
      const appRoot = page.locator('[data-tertium-mode]');
      assert.equal(await shell.getAttribute('lang'), 'es');
      assert.equal(await appRoot.getAttribute('data-tertium-mode'), 'dark');
      await page.getByRole('button', {name: 'Abrir menú'}).click();
      await page.getByRole('link', {name: 'Inicio'}).waitFor();
      await page.getByRole('button', {name: 'Cerrar menú'}).click();

      // Resize the open sheet without losing the draft, then request native dismissal.
      const show = page.getByRole('button', {name: 'Show sheet'});
      const sheet = page.getByRole('dialog', {name: 'Sheet title'});
      await show.focus();
      await show.click();
      await sheet.waitFor();
      assert.equal(await appRoot.getAttribute('data-tertium-mode'), 'light');
      assert.equal(await shell.getAttribute('lang'), 'en');
      await sheet.getByRole('button', {name: 'Cancel'}).waitFor();
      assert.ok((await sheet.boundingBox()).x > 0);
      const draft = sheet.getByRole('textbox', {name: 'Draft'});
      await draft.fill('Pending');
      await page.setViewportSize({width: 390, height: 800});
      const box = await sheet.boundingBox();
      assert.equal(box.width, 390);
      assert.ok(Math.abs(box.y + box.height - 800) <= 1);
      assert.equal(await draft.inputValue(), 'Pending');
      await page.keyboard.press('Escape');
      await page.getByText('Dismissed', {exact: true}).waitFor();
      assert.ok(await show.evaluate(button => button.matches(':focus')));

      // Replacing the translations restores the manifest label for missing entries.
      const menu = page.getByRole('button', {name: 'Open menu'});
      const close = page.getByRole('button', {name: 'Close menu'});
      const triggerBox = await menu.boundingBox();
      await menu.click();
      await page.getByRole('link', {name: 'Home'}).waitFor();
      assert.deepEqual(await close.boundingBox(), triggerBox);
      await close.click();
      assert.ok(await menu.evaluate(button => button.matches(':focus')));

      // Tapping outside the left panel closes it without navigating.
      await menu.click();
      await page.mouse.click(380, 200);
      await close.waitFor({state: 'hidden'});
      assert.equal(await menu.getAttribute('aria-expanded'), 'false');

      // While locked, Escape cannot close the sheet. A controller update still can.
      await show.click();
      assert.equal(await draft.inputValue(), '');
      await sheet.getByRole('button', {name: 'Lock'}).click();
      await sheet.locator('button:disabled').waitFor();
      await page.keyboard.press('Escape');
      await sheet.getByRole('button', {name: 'Save sheet'}).click();
      await sheet.waitFor({state: 'hidden'});
      await page.getByText('Sheet saved', {exact: true}).waitFor();
      assert.equal(await reference.inputValue(), 'ABC');
    });
    // Deployment retains the previous asset set. An open tab keeps its original WASM.
    await inBrowser(chromium, async oldTab => {
      await oldTab.goto(built);
      await oldTab.getByRole('textbox', {name: 'Reference code'}).fill('ABC');
      const assets = join(app, 'dist/web/assets');
      const oldAssets = join(scratch, 'previous');
      await cp(assets, oldAssets, {recursive: true});
      const original = JSON.stringify(screen);
      await writeFile(screenPath, original.replace('Reference code', 'New reference'));
      run(app, 'build', 'web');
      const before = await readdir(oldAssets);
      const after = await readdir(assets);
      for (const extension of ['.wasm', '.js']) {
        assert.ok(after.some(file => file.endsWith(extension) && !before.includes(file)));
      }
      await cp(oldAssets, assets, {recursive: true, force: false});
      const newTab = await oldTab.context().newPage();
      await newTab.goto(built + '?release=2');
      await newTab.getByRole('textbox', {name: 'New reference'}).waitFor({timeout: 6000});
      await oldTab.getByRole('button', {name: 'Check code'}).click();
      await oldTab.getByText('Code accepted.').waitFor();
      await writeFile(screenPath, original);
    });
  });
  const dev = 'http://localhost:3000/';
  await serve(cli, ['dev', 'web'], dev, () => inBrowser(chromium, async page => {
    const wasm = join(app, '.tertium/hosts/web/pkg/app_bg.wasm');
    const { stat } = await import('node:fs/promises');
    const initialWasm = (await stat(wasm)).mtimeMs;
    await page.goto(dev);
    await page.getByRole('textbox', {name: 'Reference code'}).waitFor();
    await page.getByRole('button', {name: 'Rate'}).waitFor();
    // Exercise a separate session so the fatal case cannot stop the preview app.
    const diagnostics = [];
    page.on('console', message => {
      if (message.text().startsWith('[Tertium]')) diagnostics.push([message.type(), message.text()]);
    });
    const result = await page.evaluate(async () => {
      const {open_web_app_session} = await import('/pkg/app.js');
      const session = open_web_app_session(() => {});
      try {
        const id = session.session_id();
        const rejected = session.dispatch_event_json('private draft') === undefined;
        const batch = session.dispatch_event_json(JSON.stringify({kind: 'startup', path: '/', foreground: true}));
        session.close();
        try { session.dispatch_event_json('private draft'); }
        catch (error) { return {id, rejected, sequence: JSON.parse(batch).sequence, fatal: String(error)}; }
        throw new Error('Closed session accepted input');
      } finally { session.free(); }
    });
    assert.equal(result.rejected, true);
    assert.equal(result.sequence, 1);
    assert.equal(result.fatal, 'Tertium app session is closed');
    assert.deepEqual(diagnostics, process.env.TERTIUM_SESSION_DIAGNOSTICS === '1' ? [
      ['warning', `[Tertium] Session ${result.id}: rejected InvalidEvent`],
      ['error', `[Tertium] Session ${result.id}: fatal Closed — session stopped`],
    ] : []);
    const source = JSON.stringify(screen);
    await writeFile(screenPath, source.replace('Reference code', 'Updated label'));
    await page.getByRole('textbox', {name: 'Updated label'}).waitFor();
    await writeFile(screenPath, source.replaceAll('/reference', '/missing'));
    await page.getByText(/index\.t\.json.*\/missing/).waitFor();
    await page.getByRole('textbox', {name: 'Updated label'}).waitFor();
    await writeFile(screenPath, source);
    await page.getByRole('textbox', {name: 'Reference code'}).waitFor();
    assert.equal((await stat(wasm)).mtimeMs, initialWasm);
    // Unlike a label, changing the source ID requires new dispatch wiring.
    const renamed = source.replaceAll('"submit"', '"confirm"').replace('Reference code', 'Rewired');
    await writeFile(screenPath, renamed);
    await page.getByRole('textbox', {name: 'Rewired'}).waitFor({timeout: 20000});
    assert.notEqual((await stat(wasm)).mtimeMs, initialWasm);
    await page.getByRole('button', {name: 'Check code'}).click();
    await page.getByText('Enter at least three characters.').waitFor();
  }));
  console.log('Generated Web builds and preview passed');
} finally {
  await rm(scratch, { recursive: true, force: true });
}
