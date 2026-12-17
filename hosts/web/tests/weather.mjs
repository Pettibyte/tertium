/**
 * Build the weather sample and exercise it fully offline.
 *
 * The journey builds with a deployment base path, serves the bundle with a
 * server rewrite, and intercepts every NWS request: data comes from the same
 * fixture files the Rust tests use, and icons come from local PNGs. No live
 * NWS access is needed. Run `cargo build -p tertium-compiler --bin ttm` first.
 */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { readFile, rm } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, expect } from '@playwright/test';

const checkout = fileURLToPath(new URL('../../../', import.meta.url));
const cli = resolve(process.argv[2] ?? join(checkout, 'target/debug/ttm'));
const sample = join(checkout, 'samples/weather');
const fixtures = join(sample, 'fixtures/nws');
const icons = join(sample, 'fixtures/icons');
const port = process.env.WEATHER_TEST_PORT ?? '4375';
// A project-site style base path, like GitHub Pages under a repository name.
const base = '/weather/';
const origin = `http://127.0.0.1:${port}`;
const appUrl = `${origin}${base}`;

// The fixture coordinate pairs and their station identifiers, keyed to fixture sets.
const POINTS = {
  '47.6062,-122.3321': 'seattle',
  '25.7617,-80.1918': 'miami',
  '34.0522,-118.2437': 'night',
  '41.8781,-87.6298': 'broken',
  '36.1699,-115.1398': 'unsaved',
  '39.7392,-104.9903': 'denver',
  '33.4484,-112.074': 'phoenix',
  '32.2226,-110.9747': 'nulls',
};
const STATIONS = {
  KSEA: 'seattle', KMIA: 'miami', KKLX: 'night', KORD: 'broken',
  KLAS: 'unsaved', KDEN: 'denver', KPHX: 'phoenix', KTUS: 'nulls',
};

// Per-scenario fault injection, read by the interceptor below.
const faults = {
  failPoints: false,
  failForecast: false,
  failStations: false,
  failObservation: false,
  slowForecastMs: 0,
  corruptIcons: false,
  missingIcons: false,
};

/** Map one intercepted NWS path onto its fixture file, or null. */
function fixtureFor(path) {
  if (path.startsWith('/points/')) {
    const key = POINTS[path.slice('/points/'.length)];
    return key ? join(fixtures, key, 'points.json') : null;
  }
  const forecast = /^\/fixture\/(\w+)\/forecast$/.exec(path);
  if (forecast) return join(fixtures, forecast[1], 'forecast.json');
  const stations = /^\/fixture\/(\w+)\/stations$/.exec(path);
  if (stations) return join(fixtures, stations[1], 'stations.json');
  const observation = /^\/stations\/(\w+)\/observations\/latest$/.exec(path);
  if (observation) {
    const key = STATIONS[observation[1]];
    return key ? join(fixtures, key, 'observation.json') : null;
  }
  return null;
}

/** The injected failure for one fixture request type, if any. */
function failureFor(path) {
  const type = path.startsWith('/points/')
    ? 'points'
    : path.includes('/forecast')
      ? 'forecast'
      : path.includes('/observations/')
        ? 'observation'
        : path.includes('/stations')
          ? 'stations'
          : null;
  return type && faults[`fail${type[0].toUpperCase()}${type.slice(1)}`] ? type : null;
}

/** Parse the numeric offset of an ISO timestamp into minutes. */
function offsetMinutes(text) {
  const match = /[+-]\d{2}:\d{2}$/.exec(text);
  if (!match) return 0;
  const offset = match[0];
  const sign = offset[0] === '-' ? -1 : 1;
  return sign * (Number(offset.slice(1, 3)) * 60 + Number(offset.slice(4, 6)));
}

/**
 * Shift one ISO timestamp, keeping its original offset spelling.
 *
 * The fixtures describe a week around a fixed anchor instant. Re-anchoring
 * keeps "today" periods upcoming and the night periods current whenever the
 * journey runs, without a time-zone database.
 */
function shiftIso(text, shiftMs) {
  const match =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(Z|[+-]\d{2}:\d{2})$/.exec(text);
  if (!match) return text;
  const [, year, month, day, hour, minute, second, offset] = match;
  const offsetMs = offset === 'Z' ? 0 : offsetMinutes(text) * 60_000;
  const instant =
    Date.UTC(Number(year), Number(month) - 1, Number(day), Number(hour), Number(minute), Number(second)) -
    offsetMs;
  const pad = value => String(value).padStart(2, '0');
  if (offset === 'Z') return new Date(instant + shiftMs).toISOString().replace(/\.\d{3}Z$/, 'Z');
  const local = new Date(instant + shiftMs + offsetMs);
  return (
    `${local.getUTCFullYear()}-${pad(local.getUTCMonth() + 1)}-${pad(local.getUTCDate())}` +
    `T${pad(local.getUTCHours())}:${pad(local.getUTCMinutes())}:${pad(local.getUTCSeconds())}${offset}`
  );
}

/** Recursively shift every startTime, endTime, and timestamp in a body. */
function shiftTimestamps(node, shiftMs) {
  if (Array.isArray(node)) return node.map(item => shiftTimestamps(item, shiftMs));
  if (node && typeof node === 'object') {
    for (const [key, value] of Object.entries(node)) {
      if (typeof value === 'string' && ['startTime', 'endTime', 'timestamp'].includes(key)) {
        node[key] = shiftIso(value, shiftMs);
      } else {
        node[key] = shiftTimestamps(value, shiftMs);
      }
    }
  }
  return node;
}

/**
 * Compute the shift that places a fixture's first period at the location's
 * current civil date, same local hour. Every period then keeps its day/night
 * structure relative to "today".
 */
function anchorShift(firstStart) {
  const match =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(Z|[+-]\d{2}:\d{2})$/.exec(firstStart);
  if (!match) return 0;
  const offsetMs = offsetMinutes(firstStart) * 60_000;
  const instant =
    Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]),
      Number(match[4]), Number(match[5]), Number(match[6])) - offsetMs;
  // The location's civil date right now, read at the fixture's offset.
  // Wall-clock time is UTC plus the offset, so add the signed offset.
  const local = new Date(Date.now() + offsetMs);
  const anchor =
    Date.UTC(local.getUTCFullYear(), local.getUTCMonth(), local.getUTCDate(),
      Number(match[4]), Number(match[5]), Number(match[6])) - offsetMs;
  return anchor - instant;
}

/** Intercept every NWS request: fixtures, icons, faults, and timestamp anchoring. */
async function intercept(context, requests) {
  await context.route('https://api.weather.gov/**', async route => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    // The request log tracks weather-data requests only. Icons are
    // renderer-managed images that reload on every mount; they are not the
    // "weather requests" the cache acceptance checks count.
    if (!path.startsWith('/icons/fixture/')) {
      requests.push(path);
    }
    // Renderer-managed images use the browser default; serve them locally.
    if (path.startsWith('/icons/fixture/')) {
      const name = path.slice('/icons/fixture/'.length);
      if (faults.corruptIcons && name.endsWith('-night.png')) {
        return route.fulfill({ status: 200, contentType: 'image/png', body: 'not a png' });
      }
      if (faults.missingIcons && name.endsWith('-obs.png')) {
        return route.fulfill({ status: 404, body: '' });
      }
      try {
        return route.fulfill({
          status: 200,
          contentType: 'image/png',
          body: await readFile(join(icons, name)),
        });
      } catch {
        return route.fulfill({ status: 404, body: '' });
      }
    }
    if (failureFor(path)) {
      return route.fulfill({ status: 500, contentType: 'application/json', body: '{"injected":true}' });
    }
    const file = fixtureFor(path);
    if (!file) return route.fulfill({ status: 404, contentType: 'application/json', body: '{}' });
    if (path.includes('/forecast') && faults.slowForecastMs) {
      await new Promise(done => setTimeout(done, faults.slowForecastMs));
    }
    let body = JSON.parse(await readFile(file, 'utf8'));
    const periods = body.properties?.periods;
    if (Array.isArray(periods) && periods.length) {
      shiftTimestamps(body, anchorShift(periods[0].startTime));
    } else if (typeof body.properties?.timestamp === 'string') {
      shiftTimestamps(body, anchorShift(body.properties.timestamp));
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: { 'Cache-Control': 'public, max-age=3600' },
      body: JSON.stringify(body),
    });
  });
}

const text = (page, value) => page.getByText(value, { exact: true });
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, name) => page.getByRole('textbox', { name, exact: true });

/** The namespaced localStorage key the Web host writes. */
const storageKey = key => `tertium:${JSON.stringify(['weather', key])}`;

async function readStorage(page, key) {
  return page.evaluate(key => window.localStorage.getItem(key), storageKey(key));
}

async function writeStorage(page, key, value) {
  await page.evaluate(
    ([key, value]) => window.localStorage.setItem(key, value),
    [storageKey(key), value],
  );
}

/** Open one scenario: a fresh context with its own request log. */
async function scenario(browser, { timezone } = {}) {
  const context = await browser.newContext(timezone ? { timezoneId: timezone } : {});
  const requests = [];
  await intercept(context, requests);
  const page = await context.newPage();
  // Surface page-level failures instead of a bare locator timeout.
  page.on('pageerror', error => console.error('PAGEERROR:', String(error).slice(0, 400)));
  const goto = (path = '') => page.goto(appUrl + path.replace(/^\//, ''));
  return { context, page, requests, goto };
}

/** The five seeded cities, in order. */
const SEEDED = [
  'Seattle · 47.6062, -122.3321',
  'Los Angeles · 34.0522, -118.2437',
  'Chicago · 41.8781, -87.6298',
  'New York · 40.7128, -74.006',
  'Miami · 25.7617, -80.1918',
];

async function assertSeeded(page) {
  await expect(text(page, 'Saved locations')).toBeVisible();
  for (const city of SEEDED) await expect(text(page, city)).toBeVisible();
}

/** Open the drawer and follow one of its links. */
async function drawerGo(page, label) {
  await page.locator('[aria-haspopup="dialog"]').first().click();
  await page.locator('nav a', { hasText: label }).click();
}

async function main() {
  // Build once with the deployment prefix, exactly like a Pages project site.
  execFileSync(cli, ['build', 'web'], {
    cwd: sample,
    env: { ...process.env, TERTIUM_WEB_BASE: base },
    stdio: 'inherit',
  });
  const web = join(sample, '.tertium/hosts/web');
  // The preview must use the same deployment base as the build.
  const server = spawn(
    'node',
    [
      join(web, 'node_modules/vite/bin/vite.js'),
      'preview', web,
      '--config', join(web, 'vite.config.mjs'),
      '--host', '127.0.0.1', '--port', port, '--strictPort',
    ],
    { cwd: sample, stdio: 'inherit', detached: true, env: { ...process.env, TERTIUM_WEB_BASE: base } },
  );
  const browser = await chromium.launch();
  try {
    for (let attempt = 0; ; attempt++) {
      if (server.exitCode !== null) throw new Error('The preview server exited');
      if (attempt > 200) throw new Error('The preview server did not start');
      if (await fetch(appUrl).then(response => response.ok, () => false)) break;
      await new Promise(done => setTimeout(done, 200));
    }
    await firstLaunchAndDeletion(browser);
    await addLocationsAndCoordinates(browser);
    await sheetValidationAndFocus(browser);
    await storageFailure(browser);
    await deepLinks(browser);
    await preferences(browser);
    await localizationDetails(browser);
    await cacheLifecycle(browser);
    await cardsAndImages(browser);
    await requestFailures(browser);
    await creditLink(browser);
    console.log('weather journey: all scenarios passed');
  } finally {
    await browser.close();
    if (server.exitCode === null && server.signalCode === null) {
      const exited = once(server, 'exit');
      process.kill(-server.pid, 'SIGTERM');
      await exited;
    }
  }
}

main().catch(error => {
  console.error(error);
  process.exit(1);
});
// Scenario: offline first launch seeds the five cities; deletions persist.
async function firstLaunchAndDeletion(browser) {
  const { context, page, requests, goto } = await scenario(browser);
  await goto();
  await assertSeeded(page);
  // Navigation establishes reading focus without outlining the entire page.
  const route = page.locator('[data-tertium-app]');
  await expect(route).toBeFocused();
  await expect(route).toHaveCSS('outline-style', 'none');
  await page.keyboard.press('Tab');
  await expect(button(page, 'Add')).toBeFocused();
  await expect(button(page, 'Add')).toHaveCSS('outline-style', 'solid');
  // Home never fetches weather.
  assert.deepEqual(requests, []);
  // Delete one city, restart, and it stays deleted.
  await button(page, `Delete ${SEEDED[0]}`).click();
  await expect(text(page, SEEDED[0])).toHaveCount(0);
  await expect(text(page, SEEDED[1])).toBeVisible();
  await page.reload();
  // The remaining four cities stay; Seattle does not return.
  for (const city of SEEDED.slice(1)) await expect(text(page, city)).toBeVisible();
  await expect(text(page, SEEDED[0])).toHaveCount(0);
  // Delete the rest; the last delete writes [] and the empty notice appears.
  for (const city of SEEDED.slice(1)) {
    await button(page, `Delete ${city}`).click();
  }
  await expect(text(page, 'Add a location to see its weather.')).toBeVisible();
  assert.equal(await readStorage(page, 'weather.locations.v1'), '[]');
  // A restart never restores deleted cities.
  await page.reload();
  await expect(text(page, 'Add a location to see its weather.')).toBeVisible();
  assert.equal(await readStorage(page, 'weather.locations.v1'), '[]');
  await context.close();
}

// Scenario: adding locations stores rounded coordinates and reaches NWS with them.
async function addLocationsAndCoordinates(browser) {
  const { context, page, requests, goto } = await scenario(browser);
  await goto();
  await assertSeeded(page);
  await button(page, 'Add').click();
  await expect(text(page, 'Add location')).toBeVisible();
  await field(page, 'Latitude').fill('39.7392');
  await field(page, 'Longitude').fill('-104.9903');
  await field(page, 'Label').fill('Denver office');
  await button(page, 'Save').click();
  await expect(text(page, 'Denver office · 39.7392, -104.9903')).toBeVisible();
  await button(page, 'Add').click();
  await field(page, 'Latitude').fill('33.4484');
  await field(page, 'Longitude').fill('-112.074');
  await button(page, 'Save').click();
  await expect(text(page, '33.4484, -112.074')).toBeVisible();
  // A restart keeps both additions in entry order.
  await page.reload();
  await assertSeeded(page);
  await expect(text(page, 'Denver office · 39.7392, -104.9903')).toBeVisible();
  await expect(text(page, '33.4484, -112.074')).toBeVisible();
  // Delete the first addition, open the second, and verify NWS coordinates.
  await button(page, 'Delete Denver office · 39.7392, -104.9903').click();
  await expect(text(page, 'Denver office · 39.7392, -104.9903')).toHaveCount(0);
  requests.length = 0;
  await button(page, '33.4484, -112.074').click();
  await expect(text(page, 'Current conditions')).toBeVisible();
  assert.ok(requests.includes('/points/33.4484,-112.074'));
  await context.close();
}

// Scenario: validation errors, duplicates, Cancel, and focus return.
async function sheetValidationAndFocus(browser) {
  const { context, page, goto } = await scenario(browser);
  await goto();
  await button(page, 'Add').click();
  // Blank and nonnumeric values show errors beside the fields.
  await button(page, 'Save').click();
  await expect(text(page, 'Enter a value.').first()).toBeVisible();
  await field(page, 'Latitude').fill('abc');
  await button(page, 'Save').click();
  await expect(text(page, 'Enter a number.')).toBeVisible();
  // Out-of-range values.
  await field(page, 'Latitude').fill('91');
  await field(page, 'Longitude').fill('181');
  await button(page, 'Save').click();
  await expect(text(page, 'Latitude must be between -90 and 90.')).toBeVisible();
  await expect(text(page, 'Longitude must be between -180 and 180.')).toBeVisible();
  // A duplicate rounded pair is rejected.
  await field(page, 'Latitude').fill('47.6062');
  await field(page, 'Longitude').fill('-122.3321');
  await button(page, 'Save').click();
  await expect(text(page, 'This location is already saved.')).toBeVisible();
  // The sheet never closed during any of this.
  await expect(text(page, 'Add location')).toBeVisible();
  // Cancel discards the draft and returns focus to Add.
  await button(page, 'Cancel').click();
  await expect(text(page, 'Add location')).toHaveCount(0);
  await expect(button(page, 'Add')).toBeFocused();
  // Reopening shows an empty draft.
  await button(page, 'Add').click();
  await expect(field(page, 'Latitude')).toHaveValue('');
  await expect(field(page, 'Longitude')).toHaveValue('');
  await context.close();
}

// Scenario: a storage failure keeps the previous list and explains.
async function storageFailure(browser) {
  const { context, page, goto } = await scenario(browser);
  await page.addInitScript(() => {
    const original = Storage.prototype.setItem;
    // The flag lets the scenario repair storage without reloading.
    window.__blockLocations = true;
    Storage.prototype.setItem = function (key, value) {
      if (window.__blockLocations && key.includes('weather.locations.v1')) {
        throw new DOMException('', 'QuotaExceededError');
      }
      original.call(this, key, value);
    };
  });
  await goto();
  // Initialization could not write the seed, so Home shows Retry.
  await expect(text(page, 'Saved locations could not be read. Select Retry to try again.')).toBeVisible();
  // Mutations are blocked while initialization failed.
  await expect(button(page, 'Add')).toBeVisible();
  await button(page, 'Add').click();
  await expect(text(page, 'Add location')).toHaveCount(0);
  // Repair storage, then Retry seeds the list.
  await page.evaluate(() => {
    window.__blockLocations = false;
  });
  await button(page, 'Retry').click();
  await assertSeeded(page);
  await context.close();
}

// Scenario: deep links work cold, warm, and on reload; invalid links never request.
async function deepLinks(browser) {
  const { context, page, requests, goto } = await scenario(browser);
  // A cold start on an unsaved link loads weather without a saved record.
  await goto('locations/361699_-1151398');
  await expect(text(page, '36.1699, -115.1398')).toBeVisible();
  await expect(text(page, 'Current conditions')).toBeVisible();
  assert.ok(requests.includes('/points/36.1699,-115.1398'));
  // Opening a link does not change the saved list.
  const list = JSON.parse(await readStorage(page, 'weather.locations.v1'));
  assert.equal(list.length, 5);
  assert.ok(!JSON.stringify(list).includes('36.1699'));
  // A reload preserves the route and the content.
  await page.reload();
  await expect(text(page, '36.1699, -115.1398')).toBeVisible();
  // While the app runs, another unsaved link still works and shows
  // coordinates only, because no record exists.
  await goto();
  await assertSeeded(page);
  await goto('locations/397392_-1049903');
  await expect(text(page, '39.7392, -104.9903')).toBeVisible();
  await expect(text(page, 'Current conditions')).toBeVisible();
  // An invalid link is rejected before any request.
  requests.length = 0;
  await goto('locations/garbage');
  await expect(text(page, 'Invalid location')).toBeVisible();
  await expect(button(page, 'Home')).toBeVisible();
  assert.deepEqual(requests, []);
  // The Home action returns to the picker.
  await button(page, 'Home').click();
  await assertSeeded(page);
  await context.close();
}

// Scenario: language and theme apply across surfaces, restore on restart,
// and survive a deep-link visit; English and light restore afterwards.
async function preferences(browser) {
  const { context, page, goto } = await scenario(browser);
  await goto();
  await assertSeeded(page);
  // Open location A.
  await page.getByRole('button', { name: SEEDED[0], exact: true }).click();
  await expect(text(page, 'Current conditions')).toBeVisible();
  // Settings: choose Español and apply, then turn dark mode on.
  await drawerGo(page, 'Settings');
  await expect(text(page, 'Language')).toBeVisible();
  await page.getByLabel('Español', { exact: true }).click();
  await button(page, 'Apply language').click();
  await expect(text(page, 'Idioma')).toBeVisible();
  // The toggle label is localized too.
  await button(page, 'Modo oscuro: desactivado').click();
  await expect(text(page, 'Modo oscuro: activado')).toBeVisible();
  assert.equal(await page.getAttribute('#app', 'data-tertium-mode'), 'dark');
  // A short page still paints the document canvas, including beyond the app content.
  await expect(page.locator('html')).toHaveCSS('color-scheme', 'dark');
  const surfaceColor = await page.locator('#app').evaluate(node => getComputedStyle(node).backgroundColor);
  await expect(page.locator('body')).toHaveCSS('background-color', surfaceColor);
  assert.ok(await page.locator('#app').evaluate(node => node.getBoundingClientRect().height >= innerHeight));
  // Both choices are stored.
  assert.equal(await readStorage(page, 'weather.language.v1'), '"es"');
  assert.equal(await readStorage(page, 'weather.theme.v1'), '"dark"');
  // The drawer follows the language.
  await page.locator('[aria-haspopup="dialog"]').first().click();
  await expect(page.locator('nav a', { hasText: 'Inicio' })).toBeVisible();
  await expect(page.locator('nav a', { hasText: 'Ajustes' })).toBeVisible();
  await page.locator('nav a', { hasText: 'Inicio' }).click();
  // Back on Home the row actions are Spanish too.
  await expect(button(page, `Eliminar ${SEEDED[0]}`)).toBeVisible();
  // Location A renders its cards in Spanish, with translated conditions.
  await page.getByRole('button', { name: SEEDED[0], exact: true }).click();
  await expect(text(page, 'Condiciones actuales')).toBeVisible();
  await expect(text(page, '68 °F · Mayormente nublado')).toBeVisible();
  await expect(text(page, /Estación KSEA · Observado \d{2}:\d{2} UTC/)).toBeVisible();
  // Open location B, then return to A through Back and verify the new
  // preferences on A's cards.
  await drawerGo(page, 'Inicio');
  await page.getByRole('button', { name: SEEDED[4], exact: true }).click();
  await expect(text(page, 'Condiciones actuales')).toBeVisible();
  await page.goBack();
  await expect(text(page, 'Ubicaciones guardadas')).toBeVisible();
  await page.getByRole('button', { name: SEEDED[0], exact: true }).click();
  await expect(text(page, 'Condiciones actuales')).toBeVisible();
  await expect(text(page, '68 °F · Mayormente nublado')).toBeVisible();
  assert.equal(await page.getAttribute('#app', 'data-tertium-mode'), 'dark');
  // A restart through a deep link restores both preferences.
  await goto('locations/476062_-1223321');
  await expect(text(page, 'Condiciones actuales')).toBeVisible();
  assert.equal(await page.getAttribute('#app', 'data-tertium-mode'), 'dark');
  // English and light restore as well.
  await drawerGo(page, 'Ajustes');
  await page.getByLabel('English', { exact: true }).click();
  // The Settings page is still Spanish until the apply lands.
  await button(page, 'Aplicar idioma').click();
  await expect(text(page, 'Language')).toBeVisible();
  await button(page, 'Dark mode: on').click();
  await expect(text(page, 'Dark mode: off')).toBeVisible();
  assert.equal(await page.getAttribute('#app', 'data-tertium-mode'), 'light');
  await expect(page.locator('html')).toHaveCSS('color-scheme', 'light');
  const lightColor = await page.locator('#app').evaluate(node => getComputedStyle(node).backgroundColor);
  await expect(page.locator('body')).toHaveCSS('background-color', lightColor);
  assert.notEqual(lightColor, surfaceColor);
  assert.equal(await readStorage(page, 'weather.language.v1'), '"en"');
  assert.equal(await readStorage(page, 'weather.theme.v1'), '"light"');
  await context.close();
}

// Scenario: translated conditions, an unknown English phrase, and the
// cross-date "Esta noche" heading with a device timezone that differs.
async function localizationDetails(browser) {
  const { context, page, goto } = await scenario(browser, { timezone: 'Asia/Tokyo' });
  await page.addInitScript(() => {
    window.localStorage.setItem('tertium:["weather","weather.language.v1"]', '"es"');
  });
  await goto('locations/476062_-1223321');
  // The location's night is "Esta noche" even though the device is a day ahead.
  await expect(text(page, 'Esta noche')).toBeVisible();
  // A known phrase translates; the forecast cards are Spanish throughout.
  await expect(text(page, '68 °F · Mayormente nublado')).toBeVisible();
  await expect(page.getByText('Wind ', { exact: false })).toHaveCount(0);
  // Miami keeps an unknown phrase in English while the rest is Spanish.
  // The card text is one node: "53 °F · <condition>".
  await goto();
  await page.getByRole('button', { name: SEEDED[4], exact: true }).click();
  await expect(text(page, '53 °F · Patchy fog developing')).toBeVisible();
  // Several day periods share this wind line; one proves the translation.
  await expect(text(page, 'Viento S 6 mph').first()).toBeVisible();
  await context.close();
}

// Scenario: cache freshness, corrupt entries, quota tolerance, deletion, and
// a stale section whose refresh fails.
async function cacheLifecycle(browser) {
  const { context, page, requests, goto } = await scenario(browser);
  // Wait for both asynchronous sections to reach storage before testing a restart.
  await goto('locations/476062_-1223321');
  await expect(text(page, 'Current conditions')).toBeVisible();
  await expect.poll(async () => {
    const report = JSON.parse(await readStorage(page, 'weather.report.v2.476062_-1223321'));
    return Boolean(report?.forecast && report?.observation);
  }).toBe(true);
  const firstVisit = requests.length;
  assert.ok(firstVisit > 0);
  // A restart with fresh data needs no weather requests.
  requests.length = 0;
  await page.reload();
  await expect(text(page, 'Current conditions')).toBeVisible();
  assert.deepEqual(requests, []);
  // Expire only the forecast and refresh it alone.
  const cached = JSON.parse(await readStorage(page, 'weather.report.v2.476062_-1223321'));
  cached.forecast.expires_at = 1;
  await writeStorage(page, 'weather.report.v2.476062_-1223321', JSON.stringify(cached));
  requests.length = 0;
  await page.reload();
  await expect(text(page, 'Current conditions')).toBeVisible();
  assert.deepEqual(requests, ['/fixture/seattle/forecast']);
  // A failed refresh keeps the section with a warning and Retry.
  faults.failForecast = true;
  const stale = JSON.parse(await readStorage(page, 'weather.report.v2.476062_-1223321'));
  stale.forecast.expires_at = 1;
  await writeStorage(page, 'weather.report.v2.476062_-1223321', JSON.stringify(stale));
  requests.length = 0;
  await page.reload();
  await expect(text(page, /Updated \d{2}:\d{2} UTC\. The refresh failed\./)).toBeVisible();
  await expect(button(page, 'Retry')).toBeVisible();
  // The observation stayed usable and its cache untouched.
  await expect(text(page, '68 °F · Mostly cloudy')).toBeVisible();
  faults.failForecast = false;
  // A corrupt entry is ignored without touching the saved list.
  await writeStorage(page, 'weather.report.v2.476062_-1223321', '{corrupt');
  requests.length = 0;
  await page.reload();
  await expect(text(page, 'Current conditions')).toBeVisible();
  assert.ok(requests.includes('/points/47.6062,-122.3321'));
  const list = JSON.parse(await readStorage(page, 'weather.locations.v1'));
  assert.equal(list.length, 5);
  // A quota failure on the cache write never hides a successful response.
  await page.addInitScript(() => {
    const original = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key.includes('weather.report')) throw new DOMException('', 'QuotaExceededError');
      original.call(this, key, value);
    };
  });
  await goto('locations/257617_-801918');
  await expect(text(page, 'Current conditions')).toBeVisible();
  await expect(text(page, '75.2 °F · Clear')).toBeVisible();
  // Deleting a saved location removes its cached report.
  await goto();
  await button(page, `Delete ${SEEDED[0]}`).click();
  await expect(text(page, SEEDED[0])).toHaveCount(0);
  const seattleCache = storageKey('weather.report.v2.476062_-1223321');
  assert.equal(await page.evaluate(key => window.localStorage.getItem(key), seattleCache), null);
  await context.close();
}

// Scenario: 15 cards and 15 loaded images, broken and missing icons, null
// measurements, units, and the observation time.
async function cardsAndImages(browser) {
  const { context, page, goto } = await scenario(browser);
  await goto('locations/476062_-1223321');
  await expect(text(page, 'Current conditions')).toBeVisible();
  const images = page.locator('img');
  await expect(images).toHaveCount(15);
  await expect
    .poll(async () =>
      images.evaluateAll(nodes => nodes.every(node => node.complete && node.naturalWidth > 0)),
    )
    .toBe(true);
  // Shared Column composition aligns observation and forecast cards at every width.
  for (const width of [1100, 390]) {
    await page.setViewportSize({ width, height: 900 });
    const cards = page.locator('.a2ui-card');
    await expect(cards).toHaveCount(15);
    const [observation, first, second] = await cards.evaluateAll(nodes => nodes.slice(0, 3).map(node => {
      const { left, right, top, bottom } = node.getBoundingClientRect();
      return { left, right, top, bottom };
    }));
    assert.ok(Math.abs(observation.left - first.left) < 1);
    assert.ok(Math.abs(observation.right - first.right) < 1);
    assert.ok(first.top > observation.bottom);
    assert.ok(first.top - observation.bottom <= 32, 'Keep a small observation/forecast margin');
    assert.ok(second.top > first.bottom && second.top - first.bottom <= 32, `Forecast gap at ${width}px: ${second.top - first.bottom}`);
  }
  // Units and the observation time are visible on the English card.
  await expect(text(page, '68 °F · Mostly cloudy')).toBeVisible();
  await expect(text(page, /Station KSEA · Observed \d{2}:\d{2} UTC/)).toBeVisible();
  // Broken and missing icons keep every card's text visible.
  faults.corruptIcons = true;
  faults.missingIcons = true;
  await goto('locations/340522_-1182437');
  await expect(text(page, 'Current conditions')).toBeVisible();
  await expect(text(page, /Station KKLX · Observed \d{2}:\d{2} UTC/)).toBeVisible();
  assert.equal(await images.count() >= 15, true);
  faults.corruptIcons = false;
  faults.missingIcons = false;
  // A null measurement renders without a zero; the session stays alive.
  await goto('locations/322226_-1109747');
  await expect(text(page, 'Muggy')).toBeVisible();
  await expect(text(page, 'Current conditions')).toBeVisible();
  await drawerGo(page, 'Home');
  await assertSeeded(page);
  await context.close();

  // A fresh Los Angeles visit uses a station with measurements but no icon or description.
  const la = await scenario(browser);
  await la.page.route('**/fixture/night/stations', route => route.fulfill({
    json: { features: [{ properties: { stationIdentifier: 'FHMC1' } }] },
  }));
  await la.page.route('**/stations/FHMC1/observations/latest', route => route.fulfill({
    path: join(fixtures, 'fhmc1/observation.json'), contentType: 'application/json',
  }));
  await la.goto('locations/340522_-1182437');
  const current = la.page.locator('.a2ui-card').first();
  await expect(current.getByText('63.6 °F', { exact: true })).toBeVisible();
  await expect(current.locator('img')).toBeHidden();
  await expect(current.getByText('Humidity 38% · Dew point 37.4 °F')).toBeVisible();
  await expect(current.getByText('Wind SSE 1.9 mph')).toBeVisible();
  await expect(current.getByText('LOS ANGELES DOWNTOWN (FHMC1) · Observed 16:45 UTC')).toBeVisible();
  await la.context.close();
}

// Scenario: each request fails on its own, the other section stays usable,
// and a slow result never lands on another location.
async function requestFailures(browser) {
  const { context, page, goto } = await scenario(browser);
  // A points failure blocks both sections and keeps the location.
  faults.failPoints = true;
  await goto('locations/476062_-1223321');
  await expect(text(page, 'Current conditions could not be loaded. Select Retry to try again.')).toBeVisible();
  await expect(text(page, 'The forecast could not be loaded. Select Retry to try again.')).toBeVisible();
  await expect(button(page, 'Retry').first()).toBeVisible();
  await drawerGo(page, 'Home');
  await expect(text(page, SEEDED[0])).toBeVisible();
  // Each section failure leaves the other usable; Retry recovers one.
  faults.failPoints = false;
  faults.failForecast = true;
  await goto('locations/257617_-801918');
  await expect(text(page, '75.2 °F · Clear')).toBeVisible();
  await expect(text(page, 'The forecast could not be loaded. Select Retry to try again.')).toBeVisible();
  faults.failForecast = false;
  faults.failObservation = true;
  await goto('locations/476062_-1223321');
  await expect(text(page, 'Current conditions could not be loaded. Select Retry to try again.')).toBeVisible();
  await expect(text(page, 'Today')).toBeVisible();
  // Recover the observation with its Retry button once the fault is cleared.
  faults.failObservation = false;
  await button(page, 'Retry').first().click();
  await expect(text(page, '68 °F · Mostly cloudy')).toBeVisible();
  // A slow result for one location never appears on another.
  faults.slowForecastMs = 3000;
  await goto('locations/476062_-1223321');
  await drawerGo(page, 'Home');
  await page.getByRole('button', { name: SEEDED[4], exact: true }).click();
  await expect(text(page, '75.2 °F · Clear')).toBeVisible();
  await page.waitForTimeout(3500);
  // Seattle's late observation never lands on Miami's page.
  await expect(text(page, '68 °F · Mostly cloudy')).toHaveCount(0);
  await expect(text(page, '75.2 °F · Clear')).toBeVisible();
  await context.close();
}

// Scenario: the NWS credit link opens through the Basic Catalog openUrl action.
async function creditLink(browser) {
  const { context, page, goto } = await scenario(browser);
  const opened = [];
  await context.route('https://www.weather.gov/**', route => {
    opened.push(route.request().url());
    return route
      .fulfill({ status: 200, contentType: 'text/html', body: '<title>intercepted</title>' })
      .catch(() => {});
  });
  await goto('settings');
  await expect(text(page, 'About')).toBeVisible();
  await expect(text(page, /National Weather Service receives the coordinates/)).toBeVisible();
  const popup = page.waitForEvent('popup', { timeout: 4000 }).catch(() => null);
  await button(page, 'National Weather Service').click();
  await expect.poll(() => opened.length).toBeGreaterThanOrEqual(1);
  assert.ok(opened[0].startsWith('https://www.weather.gov/documentation/services-web-api'));
  await popup;
  await context.close();
}
