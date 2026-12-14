import { expect, test } from '@playwright/test';
import { readFile } from 'node:fs/promises';

const formPath = new URL('../../../samples/validation-form/', import.meta.url);

test('the generated WASM binding follows the shared session fixtures', async ({ page }) => {
  const fixtures = new URL('../../../tests/session/validation-form.json', import.meta.url);
  const steps = JSON.parse(await readFile(fixtures, 'utf8'));
  const form = JSON.parse(await readFile(new URL('app/index.t.json', formPath), 'utf8'));
  steps[0].batch.messages.unshift(form);

  // Load the generated binding, including its JS snippets, without a second app bootstrap.
  const generated = new URL('.tertium/hosts/web/', formPath);
  await page.route('**/pkg/**', route => {
    const path = new URL(route.request().url()).pathname.slice(1);
    return route.fulfill({ path: new URL(path, generated).pathname });
  });
  await page.goto('/');
  const replies = await page.evaluate(async (events: Record<string, unknown>[]) => {
    const entry = '/pkg/app.js';
    const { default: init, open_web_app_session } = await import(entry);
    await init();
    const session = open_web_app_session(() => {});
    try {
      const id = session.session_id();
      return events.map(event => {
        // The browser allocates a fresh ID on every open. Normalize only that ID.
        if ('sessionId' in event) event.sessionId = id;
        const reply = session.dispatch_event_json(JSON.stringify(event));
        if (reply === undefined) return { rejected: true };
        const batch = JSON.parse(reply);
        if (batch.sessionId !== id) throw new Error('Unexpected session ID');
        return { batch: { ...batch, sessionId: 7 } };
      });
    } finally {
      session.close();
      session.free();
    }
  }, steps.map(({ event }: { event: unknown }) => event));
  expect(replies).toEqual(steps.map(({ event, ...reply }: Record<string, unknown>) => reply));
});

test('the upstream renderer applies Rust validation without replacing input', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  const form = JSON.parse(await readFile(new URL('app/index.t.json', formPath), 'utf8'));
  const fixture = JSON.parse(await readFile(new URL('fixtures/validation-update.json', formPath), 'utf8'));
  const components = form.createSurface.components;
  const [fieldLabel, buttonLabel] = [
    components.find(({ id }: { id: string }) => id === 'reference').label,
    components.find(({ id }: { id: string }) => id === 'submit_label').text,
  ];
  const wasm = page.waitForResponse((response) => response.url().endsWith('.wasm'));
  await page.goto('/');
  expect((await wasm).ok()).toBe(true);
  const field = page.getByRole('textbox', { name: fieldLabel });
  const submit = page.getByRole('button', { name: buttonLabel });
  const status = page.locator('[aria-live="polite"]').filter({ hasText: fixture.updateDataModel.value });

  await field.fill('AB');
  const original = await field.elementHandle();
  await field.evaluate(node => (node as HTMLInputElement).setSelectionRange(1, 1));
  // Programmatic activation keeps focus on the field while the patch arrives.
  await submit.evaluate((element) => {
    if (!(element instanceof HTMLElement)) throw new Error('Expected an HTML button');
    element.click();
  });
  await expect(status).toBeVisible();
  await expect(field).toHaveValue('AB');
  await expect(field).toBeFocused();
  expect(await field.evaluate(node => (node as HTMLInputElement).selectionStart)).toBe(1);
  expect(await field.evaluate((node, previous) => node === previous, original)).toBe(true);

  await field.press('End');
  await field.press('C');
  await submit.focus();
  await submit.press('Enter');
  await expect(page.locator('[aria-live="polite"]').filter({ hasText: 'Code accepted.' })).toBeVisible();
  await expect(status).toHaveCount(0);
  await expect(field).toHaveValue('ABC');
  await expect(submit).toBeFocused();
  expect(await field.evaluate((node, previous) => node === previous, original)).toBe(true);
  expect(errors).toEqual([]);
});
