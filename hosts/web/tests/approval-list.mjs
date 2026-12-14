/** Build the shared approval sample and check routes, page lifecycle, and storage in real browsers. */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { cp, mkdir, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, expect, firefox } from '@playwright/test';

const checkout = fileURLToPath(new URL('../../../', import.meta.url));
const cli = resolve(process.argv[2] ?? join(checkout, 'target/debug/ttm'));
const scratch = await mkdtemp(join(tmpdir(), 'tertium-approval-list-'));
const app = join(scratch, 'approval-list');
const port = process.env.APPROVAL_TEST_PORT ?? '4374';
const origin = `http://127.0.0.1:${port}`;
const url = `${origin}/approvals`;
const screenshotDir = process.env.APPROVAL_SCREENSHOTS && resolve(process.env.APPROVAL_SCREENSHOTS);
const run = (cwd, ...args) => execFileSync(cli, args, { cwd, stdio: 'inherit' });

const web = '.tertium/hosts/web';
const vite = `${web}/node_modules/vite/bin/vite.js`;

async function serve(command, args, ready, test) {
  const child = spawn(command, args, { cwd: app, stdio: 'inherit', detached: true });
  try {
    for (let n = 0; ; n++) {
      if (child.exitCode !== null || n === 200) throw new Error(`Server did not start: ${ready}`);
      if (await fetch(ready).then(r => r.ok, () => false)) break;
      await new Promise(resolve => setTimeout(resolve, 200));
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

const text = (page, value) => page.getByText(value, { exact: true });
const filterField = page => page.getByRole('textbox', { name: 'Filter', exact: true });
const button = (page, name) => page.getByRole('button', { name, exact: true });

async function assertDraft(field, value, start, end, original) {
  await expect(field).toBeFocused();
  await expect(field).toHaveValue(value);
  assert.deepEqual(await field.evaluate(node => [node.selectionStart, node.selectionEnd]), [start, end]);
  if (original) assert.equal(await field.evaluate((node, before) => node === before, original), true);
}

// Hold only the fixture's slow adapter timer. Other browser timers run normally.
async function holdSlowTimer(page) {
  await page.addInitScript(() => {
    const schedule = window.setTimeout.bind(window);
    const cancel = window.clearTimeout.bind(window);
    let release;
    let starts = 0;
    window.setTimeout = (callback, ms, ...args) => {
      if (ms !== 2000) return schedule(callback, ms, ...args);
      const timer = schedule(callback, 120_000, ...args);
      starts++;
      release = () => { cancel(timer); callback(...args); };
      return timer;
    };
    window.approvalTimer = { release: () => release(), starts: () => starts };
  });
}

async function listStates(page) {
  await holdSlowTimer(page);
  await page.goto(url);
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  const field = filterField(page);
  const refresh = button(page, 'Refresh');
  await field.fill('empty');
  await refresh.click();
  await expect(text(page, 'No approvals found.')).toBeVisible();
  await expect(text(page, 'Approve laptop purchase')).toHaveCount(0);

  await field.fill('retry');
  await refresh.click();
  const failure = text(page, 'Could not load approvals. Select Refresh to retry.');
  await expect(failure).toBeVisible();
  // This checks the live region markup, not an actual screen reader announcement.
  await expect(failure.locator('xpath=ancestor-or-self::*[@aria-live="polite"][1]')).toHaveCount(1);
  await refresh.click();
  await expect(text(page, 'Approve travel request')).toBeVisible();

  // Keep the fixture timer pending until after the draft edit and the second action.
  await field.fill('slow');
  await refresh.click();
  await expect(text(page, 'Loading approvals…')).toBeVisible();
  await field.fill('laptop');
  await field.evaluate(node => node.setSelectionRange(1, 4));
  const original = await field.elementHandle();
  // Programmatic activation leaves the field focused, so only a patch could move focus here.
  await refresh.evaluate(node => node.click());
  assert.equal(await page.evaluate(() => window.approvalTimer.starts()), 1);
  await page.evaluate(() => window.approvalTimer.release());
  await expect(text(page, 'Approve office supplies')).toBeVisible();
  await expect(text(page, 'Approve laptop purchase')).toHaveCount(0);
  await assertDraft(field, 'laptop', 1, 4, original);
  await original?.dispose();

  await refresh.click();
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  await expect(text(page, 'Approve office supplies')).toHaveCount(0);
}

async function storage(page) {
  const field = filterField(page);
  const save = button(page, 'Save filter');
  await field.fill('travel');
  await save.click();
  await expect(text(page, 'Filter saved.')).toBeVisible();

  await field.fill('unsaved');
  await page.reload();
  await expect(text(page, 'Approve travel request')).toBeVisible();
  await expect(field).toHaveValue('travel');
  await expect(text(page, 'Approve laptop purchase')).toHaveCount(0);

  for (const [failure, message] of [
    ['QuotaExceededError', 'Storage is full. Filter not saved.'],
    ['SecurityError', 'Storage is unavailable. Filter not saved.'],
  ]) {
    await page.evaluate(name => {
      // Simulate a quota failure on write or a blocked browser storage getter.
      const target = name === 'QuotaExceededError' ? Storage.prototype : window;
      const key = name === 'QuotaExceededError' ? 'setItem' : 'localStorage';
      const original = Object.getOwnPropertyDescriptor(target, key);
      const fail = () => { throw new DOMException('Injected storage failure', name); };
      Object.defineProperty(target, key, name === 'QuotaExceededError'
        ? { ...original, value: fail }
        : { ...original, get: fail });
      window.restoreStorage = () => Object.defineProperty(target, key, original);
    }, failure);
    try {
      await field.fill(`draft ${failure}`);
      await save.evaluate(node => node.click());
      await expect(text(page, message)).toBeVisible();
      await expect(text(page, 'Filter saved.')).toHaveCount(0);
      await expect(field).toBeFocused();
      await expect(field).toHaveValue(`draft ${failure}`);
    } finally {
      await page.evaluate(() => { window.restoreStorage(); delete window.restoreStorage; });
    }
  }

  await page.reload();
  await expect(field).toHaveValue('travel');
  await expect(text(page, 'Approve travel request')).toBeVisible();
  await button(page, 'Forget saved filter').click();
  await expect(text(page, 'Saved filter removed.')).toBeVisible();
  await expect(field).toHaveValue('travel');
  await page.reload();
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  await expect(field).toHaveValue('');
}

// Inject only into the scratch bootstrap. The release build above uses no test hooks.
function mountForTest(mount, container, open, ...args) {
  const trace = { events: [], requests: [], mounts: [], writes: 0, closes: 0, frees: 0 };
  const write = Storage.prototype.setItem;
  Storage.prototype.setItem = function (...args) {
    trace.writes++;
    return write.apply(this, args);
  };
  let fault;
  let visibility = 'visible';

  Object.defineProperty(document, 'visibilityState', { get: () => visibility });
  const mounted = mount(container, wake => {
    // Shared fault fixtures supply complete responses instead of corrupting Rust output.
    const fixture = window.sessionFixture;
    if (fixture?.name === 'historyFailure') {
      history.replaceState = () => { throw new Error('Injected history failure'); };
    }
    const session = fixture ? {
      session_id: () => 7,
      dispatch_event_json: () => JSON.stringify(fixture.batches.shift()),
      close() {}, free() {},
    } : open(wake);
    return {
      session_id: () => session.session_id(),
      close() { trace.closes++; session.close(); },
      free() { trace.frees++; session.free(); },
      dispatch_event_json(json) {
        const event = JSON.parse(json);
        trace.events.push(event);
        const result = session.dispatch_event_json(json);
        if (result === undefined) return result;
        const batch = JSON.parse(result);
        if (batch.mount) trace.mounts.push({ sessionId: batch.sessionId, ...batch.mount });
        trace.requests.push(...batch.requests);
        if (fault && event.name === 'save_filter') {
          // Corrupt only the reply carrying the write, never Rust state.
          if (fault === 'duplicate') batch.sequence--;
          if (fault === 'gap') batch.sequence++;
          if (fault === 'wrong session') batch.sessionId = 0;
          if (fault === 'renderer') batch.messages.push({ version: 'invalid' });
          if (fault === 'bridge') throw new Error('Injected bridge fault');
          return JSON.stringify(batch);
        }
        return result;
      },
    };
  }, ...args);
  window.__tertiumTest = {
    trace,
    navigate: mounted.navigate,
    detach: mounted.detach,
    attach: mounted.attach,
    corrupt: kind => { fault = kind; },
    visibility: next => {
      visibility = next;
      document.dispatchEvent(new Event('visibilitychange'));
    },
  };
  return mounted;
}

async function instrumentBuild() {
  const path = join(app, web, 'app.ts');
  const source = await readFile(path, 'utf8');
  assert.ok(source.includes('const close = mountApp('), 'Generated bootstrap call changed');
  await writeFile(path, source.replace('const close = mountApp(',
    `const close = (${mountForTest.toString()})(mountApp, `));
  execFileSync(process.execPath, [vite, 'build', web, '--config', `${web}/vite.config.mjs`], {
    cwd: app, stdio: 'inherit',
  });
}

const trace = page => page.evaluate(() => window.__tertiumTest.trace);
const activeMount = async page => (await trace(page)).mounts.at(-1);
const resume = page => text(page, 'Back in approvals. Select Refresh to check for changes.');
const countEvents = (trace, kind) => trace.events.filter(event => event.kind === kind).length;
const countLoads = trace => trace.requests.filter(request => request.kind === 'storageGet').length;

async function lifecycle(page) {
  // Hold both the started and the cancelled timer without waiting for wall-clock time.
  await holdSlowTimer(page);
  await page.goto(url);
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  const field = filterField(page);
  const refresh = button(page, 'Refresh');
  const initial = await activeMount(page);
  await expect(resume(page)).toHaveCount(0);
  await field.fill('slow');
  await refresh.click();
  await expect(text(page, 'Loading approvals…')).toBeVisible();

  await field.fill('unsaved draft');
  await field.evaluate(node => node.setSelectionRange(2, 6));
  const original = await field.elementHandle();
  await button(page, 'Save filter').evaluate(node => node.click());
  await expect(text(page, 'Filter saved.')).toBeVisible();
  // The next navigation should load the original unfiltered fixture.
  await page.evaluate(() => localStorage.clear());
  await page.evaluate(() => {
    window.__tertiumTest.visibility('hidden');
    window.__tertiumTest.visibility('hidden');
    window.__tertiumTest.visibility('visible');
  });
  await expect(resume(page)).toBeVisible();
  await assertDraft(field, 'unsaved draft', 2, 6, original);
  await original?.dispose();
  const resumed = await trace(page);
  const running = resumed.requests.find(request => request.kind === 'delay' && request.ms === 2000);
  assert.ok(running);
  assert.equal(await page.evaluate(() => window.approvalTimer.starts()), 1);
  assert.equal(resumed.events[0].foreground, true);
  assert.deepEqual(resumed.events.filter(event => event.kind === 'lifecycle').map(event => event.foreground), [false, true]);
  assert.equal(countEvents(resumed, 'action'), 2);
  assert.equal(resumed.writes, 1);
  assert.equal(countLoads(resumed), 1);

  // Recreate the view while the started request is still pending.
  await page.evaluate(() => window.__tertiumTest.detach());
  await expect(field).toHaveCount(0);
  await page.evaluate(() => window.__tertiumTest.attach());
  await expect(field).toHaveValue('unsaved draft');
  await expect(resume(page)).toBeVisible();
  assert.equal((await activeMount(page)).pageInstanceId, initial.pageInstanceId);
  await page.evaluate(() => window.approvalTimer.release());
  await expect(text(page, 'Approve office supplies')).toBeVisible();
  const completed = await trace(page);
  assert.equal(completed.events.filter(event => event.kind === 'result' && event.requestId === running.requestId).length, 1);
  assert.equal(countEvents(completed, 'attached'), 1);
  assert.equal(countEvents(completed, 'lifecycle'), 2);
  assert.equal(completed.writes, 1);
  assert.equal(countEvents(completed, 'action'), 2);
  assert.equal(countLoads(completed), 1);

  await field.fill('slow');
  await refresh.click();
  await expect(text(page, 'Loading approvals…')).toBeVisible();
  const abandoned = (await trace(page)).requests.at(-1);
  await useDrawer(page, 'Home');
  await expect(text(page, 'Approvals demo')).toBeVisible();
  await page.goBack();
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  const reopened = await activeMount(page);
  assert.equal(reopened.sessionId, initial.sessionId);
  assert.notEqual(reopened.pageInstanceId, initial.pageInstanceId);
  // Deliberately call the old adapter callback after its cancellation.
  await page.evaluate(() => window.approvalTimer.release());
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  await expect(text(page, 'Approve office supplies')).toHaveCount(0);
  await expect(field).toHaveValue('');
  const current = await trace(page);
  assert.equal(countLoads(current), 2);
  assert.equal(current.events.filter(event => event.kind === 'result' &&
    event.pageInstanceId === abandoned.pageInstanceId && event.requestId === abandoned.requestId).length, 0);

  await field.fill('unsaved again');
  await page.reload();
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  await expect(resume(page)).toHaveCount(0);
  const reloaded = await activeMount(page);
  assert.notEqual(reloaded.sessionId, reopened.sessionId);
  // Instance IDs are scoped to a session and can start at the same value after reload.
  assert.equal(countLoads(await trace(page)), 1);
  await expect(field).toHaveValue('');
}

async function fatalFaults(page) {
  const fixtures = JSON.parse(await readFile(join(checkout, 'tests/session/faults.json'), 'utf8'));
  await page.addInitScript(cases => {
    const name = new URL(location.href).searchParams.get('fixture');
    window.sessionFixture = cases.find(item => item.name === name);
  }, fixtures);
  for (const { name, expectedWrites, batches } of fixtures) {
    await page.goto(`${url}?fixture=${name}`);
    await expect(button(page, 'Restart')).toBeVisible();
    const failed = await trace(page);
    assert.equal(failed.writes, expectedWrites, name);
    assert.equal(failed.events.length, batches.length, name);
    assert.equal(failed.closes, 1);
    assert.equal(failed.frees, 1);
    await page.evaluate(() => window.__tertiumTest.navigate('/'));
    assert.deepEqual(await trace(page), failed, name);
  }
  await page.evaluate(() => localStorage.clear());
  // Also exercise faults after a real page mount, with a live WASM handle.
  for (const fault of ['duplicate', 'gap', 'wrong session', 'bridge', 'renderer', 'history']) {
    await page.goto(url);
    await expect(text(page, 'Approve laptop purchase')).toBeVisible();
    await filterField(page).fill('draft');
    if (fault === 'history') {
      await page.evaluate(() => {
        history.pushState = () => { throw new Error('Injected history fault'); };
        window.__tertiumTest.navigate('/');
      });
    } else {
      await page.evaluate(kind => window.__tertiumTest.corrupt(kind), fault);
      await button(page, 'Save filter').click();
    }
    await expect(page.getByRole('alert')).toContainText('may have succeeded');
    await expect(button(page, 'Restart')).toBeVisible();
    const failed = await trace(page);
    if (fault !== 'history') assert.equal(failed.requests.at(-1).kind, 'storageSet');
    assert.equal(failed.writes, 0, fault);
    assert.equal(failed.closes, 1);
    assert.equal(failed.frees, 1);
    await page.evaluate(() => {
      window.__tertiumTest.visibility('hidden');
      window.__tertiumTest.navigate('/');
      window.__tertiumTest.attach();
    });
    assert.deepEqual(await trace(page), failed, fault);
  }
  await button(page, 'Restart').click();
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
}

const drawerButton = page => button(page, 'Open navigation');
const drawer = page => page.getByRole('dialog', { name: 'Navigation' });

async function useDrawer(page, label) {
  await drawerButton(page).click();
  await drawer(page).getByRole('link', { name: label, exact: true }).click();
}

async function capture(page, name) {
  if (!screenshotDir || page.context().browser().browserType().name() !== 'chromium') return;
  await mkdir(screenshotDir, { recursive: true });
  await page.screenshot({ path: join(screenshotDir, `${name}.png`), fullPage: true });
}

async function signIn(page, code) {
  await page.getByRole('textbox', { name: 'Demo code' }).fill(code);
  await button(page, 'Continue').click();
}

async function routes(page) {
  const laptop = `${origin}/approvals/laptop-42`;
  const travel = `${origin}/approvals/travel-17`;
  const signInUrl = `${origin}/sign-in`;

  await page.goto(`${origin}/`);
  await expect(text(page, 'Approvals demo')).toBeVisible();
  await drawerButton(page).focus();
  await page.keyboard.press('Enter');
  await expect(drawer(page)).toBeVisible();
  await capture(page, '01-drawer');
  await page.keyboard.press('Escape');
  await expect(drawer(page)).not.toBeVisible();
  await expect(drawerButton(page)).toBeFocused();
  await useDrawer(page, 'Approvals');
  await expect(page).toHaveURL(url);
  await expect(text(page, 'Approve laptop purchase')).toBeVisible();
  await expect(page.locator('[data-tertium-app]')).toBeFocused();
  await capture(page, '02-approval-list');

  await button(page, 'Approve laptop purchase').click();
  await expect(page).toHaveURL(signInUrl);
  await signIn(page, 'wrong');
  await expect(text(page, 'That code did not match. Try demo.')).toBeVisible();
  await expect(text(page, 'Approval detail')).toHaveCount(0);
  await capture(page, '03-sign-in-retry');
  await signIn(page, 'demo');
  await expect(page).toHaveURL(laptop);
  await expect(text(page, 'Request ID: laptop-42')).toBeVisible();
  await capture(page, '04-approval-detail');

  // Replacing sign-in must leave the list, not sign-in, behind the detail.
  await page.goBack();
  await expect(page).toHaveURL(url);
  await expect(text(page, 'Approve travel request')).toBeVisible();
  await page.goForward();
  await expect(page).toHaveURL(laptop);
  await expect(text(page, 'Request ID: laptop-42')).toBeVisible();
  // The injected anchor stands in for a same-origin link from rendered content.
  await page.locator('[data-tertium-app]').evaluate((container, href) => {
    const anchor = document.createElement('a');
    anchor.href = href;
    anchor.textContent = 'Open linked approval';
    container.append(anchor);
  }, travel);
  await page.getByRole('link', { name: 'Open linked approval' }).click();
  await expect(page).toHaveURL(travel);
  await expect(text(page, 'Request ID: travel-17')).toBeVisible();

  await useDrawer(page, 'Approvals');
  await button(page, 'Use list as start page').click();
  await expect(text(page, 'Approval list saved as the start page.')).toBeVisible();
  await page.goto(`${origin}/`);
  await expect(page).toHaveURL(url);
  await expect(text(page, 'Approval list')).toBeVisible();

  // An explicit link wins over the saved list. A full reload starts signed out.
  await page.goto(travel);
  await expect(page).toHaveURL(signInUrl);
  await signIn(page, 'demo');
  await expect(page).toHaveURL(travel);
  await expect(text(page, 'Request ID: travel-17')).toBeVisible();
  await page.reload();
  await expect(page).toHaveURL(signInUrl);
  await signIn(page, 'demo');
  await expect(text(page, 'Request ID: travel-17')).toBeVisible();

  await page.goto(`${origin}/not-a-route`);
  await expect(page.getByRole('heading', { name: 'Page not found' })).toBeVisible();
  await page.goto(`${origin}/approvals/missing`);
  await expect(page).toHaveURL(signInUrl);
  await signIn(page, 'demo');
  await expect(page.getByRole('heading', { name: 'Access denied' })).toBeVisible();
  await expect(text(page, 'Approval detail')).toHaveCount(0);
  await capture(page, '05-access-denied');
}

async function inBothBrowsers(label, test) {
  await serve(process.execPath, [
    vite, 'preview', web, '--config', `${web}/vite.config.mjs`,
    '--host', '127.0.0.1', '--port', port, '--strictPort',
  ], url, async () => {
    for (const engine of [chromium, firefox]) {
      const browser = await engine.launch();
      try {
        const page = await browser.newPage({ viewport: { width: 800, height: 560 } });
        page.setDefaultTimeout(6000);
        const errors = [];
        page.on('pageerror', error => errors.push(error));
        await test(page);
        assert.deepEqual(errors, []);
        console.log(`Generated approval list ${label} passed (${engine.name()} ${browser.version()})`);
      } finally { await browser.close(); }
    }
  });
}

async function wakeDelivery() {
  // Block only the scratch app's load before its first host request. Nothing but
  // a deferred WASM wake can make progress. A wake during polling needs a new turn.
  const controller = join(app, 'app/approvals/index.t.rs');
  const source = await readFile(controller, 'utf8');
  const load = 'async fn load(ctx: Ctx) {';
  assert.ok(source.includes(load));
  await writeFile(controller, source.replace(load, `${load}
        let mut remaining = 2;
        std::future::poll_fn(move |cx| {
            if remaining == 0 { return std::task::Poll::Ready(()); }
            remaining -= 1;
            cx.waker().wake_by_ref();
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        }).await;`));
  run(app, 'build', 'web');
  await instrumentBuild();
  await inBothBrowsers('deferred wake', async page => {
    await page.goto(url);
    await expect(text(page, 'Approve laptop purchase')).toBeVisible();
    const { events } = await trace(page);
    assert.deepEqual(events.slice(0, 5).map(event => event.kind), ['startup', 'attached', 'wake', 'wake', 'result']);
    assert.equal(events.filter(event => event.kind === 'wake').length, 2);
  });
}

async function routedPreview() {
  const route = 'http://localhost:3000/sign-in';
  await serve(cli, ['dev', 'web'], route, async () => {
    const browser = await chromium.launch();
    try {
      const page = await browser.newPage();
      const screen = join(app, 'app/sign-in.t.json');
      const wasm = join(app, web, 'pkg/app_bg.wasm');
      const initialWasm = (await stat(wasm)).mtimeMs;
      const source = await readFile(screen, 'utf8');
      await page.goto(route);
      await expect(text(page, 'Use the sample code: demo')).toBeVisible();
      const edited = source.replace('Use the sample code: demo', 'Previewed sign-in hint');
      await writeFile(screen, edited);
      await expect(text(page, 'Previewed sign-in hint')).toBeVisible();
      await writeFile(screen, edited.replace('/status', '/bad_binding'));
      await expect(page.getByText(/sign-in\.t\.json.*\/bad_binding/)).toBeVisible();
      await expect(text(page, 'Previewed sign-in hint')).toBeVisible();
      await writeFile(screen, source);
      await expect(text(page, 'Use the sample code: demo')).toBeVisible();
      assert.equal((await stat(wasm)).mtimeMs, initialWasm);
    } finally { await browser.close(); }
  });
}

// Keep the starter Cargo paths for the scratch directory. Use the sample's real app sources.
try {
  run(scratch, 'new', 'approval-list');
  const sample = join(checkout, 'samples/approval-list');
  for (const entry of ['app', 'src', 'tertium.json']) {
    await cp(join(sample, entry), join(app, entry), { recursive: true });
  }
  run(app, 'check');
  run(app, 'build', 'web');
  await inBothBrowsers('list and storage', async page => {
    await listStates(page);
    await storage(page);
  });
  await inBothBrowsers('routing and access', routes);
  await instrumentBuild();
  await inBothBrowsers('lifecycle', lifecycle);
  await inBothBrowsers('fatal faults', fatalFaults);
  await routedPreview();
  await wakeDelivery();
} finally {
  await rm(scratch, { recursive: true, force: true });
}
