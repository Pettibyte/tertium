# Weather: a replacement sample for Tertium

Build one app in `samples/weather` for Web and iOS. Use the same A2UI pages and Rust controllers on both targets. Users can save locations offline, open a location from a link, and compare a nearby observation with a seven-day forecast.

Use the [National Weather Service (NWS) API](https://www.weather.gov/documentation/services-web-api). The app needs no account, geocoder, map, or device location permission.

## Pages and navigation

Declare **Home** and **Settings**, in that order, in the `tertium.json` drawer. Each page has an `.t.json` screen and a `.t.rs` controller under `app/`.

| Page | File stem | Behavior |
| --- | --- | --- |
| Home | `index` | Show the saved location picker at `/`. |
| Location | `locations/[locationId]` | Open coordinates from the picker or a deep link. Keep this page out of the drawer. |
| Settings | `settings` | Choose a language, switch between light and dark mode, and read about the app. |

### Home

```text
☰  Home
Saved locations                         [Add]

[Seattle · 47.6062, -122.3321]       [Delete]
[Los Angeles · 34.0522, -118.2437]   [Delete]
…
```

Use a vertical `List` with `children: { "path": "/locations", "componentId": "locationRow" }`. Repeat a `Row` with two sibling buttons. Bind both actions to the row ID, not the list index. Give each Delete button an accessible name that identifies the location. Delete must never open the location.

Keep Add visible above the list. When the user deletes the last location, show “Add a location to see its weather.” Do not fetch weather for the list.

### Add location sheet

Use a reusable Tertium `Sheet` control. On narrow Web screens, present a bottom sheet. On wide screens, present a side sheet. Use a native adaptive sheet on iOS. Leave the Basic Catalog `Modal` unchanged.

Add sets the sheet’s bound open state. The sheet hosts an A2UI subtree with labeled fields and **Cancel** and **Save** actions. Block dismissal while a write is pending.

- **Label** (optional): allow a local name such as “Office.” Always show the coordinates, even with a label.
- **Latitude** and **Longitude** (required): accept signed decimal degrees with a decimal point. Show an example and explain that west longitude is negative.
- Keep the draft as text so users can enter a minus sign or decimal point. On Save, reject blank, nonnumeric, or nonfinite values. Latitude must be within −90 to 90 and longitude within −180 to 180, inclusive.
- Round valid coordinates to four decimal places for display, comparison, and NWS requests. Reject duplicate pairs. Show errors beside the fields and keep the draft open.

Save appends the location in entry order. Close the sheet only after storage confirms the write. Cancel and platform dismissal clear the open state and discard the draft. Return focus to Add when the sheet closes. Saving does not require NWS coverage.

### Location deep links

Use the same typed route for a picker selection and an incoming HTTPS link. For example, `https://weather.example.com/locations/476062_-1223321` opens Seattle at `47.6062, -122.3321`. The domain is a placeholder.

Encode latitude first, then longitude, as signed integers in ten-thousandths of a degree. Separate them with `_`. Use one Rust type to format and parse `locationId`. Reject malformed or out-of-range values before any NWS request. Show “Invalid location” and a Home action.

A valid link works without a saved record, even after deletion or on another device. Use the local label if available. Otherwise, show the coordinates. Opening a link does not add the location to the list. Back from a picker selection returns to Home. The drawer also provides Home on direct entry.

Prefer a server rewrite to `index.html` for Web routes. On GitHub Pages, deploy the generated `404.html` and build with the correct project base. See [Web deployment](user/build-and-deploy.md). Test direct visits and reloads under the repository path.

Set `links.origin` to `https://weather.example.com` and accept the generated iOS associations for `/`, `/settings`, and `/locations/*`. Supply a test `TERTIUM_APPLE_APPLICATION_IDENTIFIER` matching the sample bundle in the simulator harness. For deployment, replace both placeholders and publish the generated `apple-app-site-association` file on the real domain. Verify association on a signed device. Without an associated installation, the same URL opens on the Web.

### Location cards

Use one scrollable column. Put the label and coordinates above a **Current conditions** `Card`. Follow it with a vertical `List` that repeats one `Card` per forecast period.

```text
Seattle · 47.6062, -122.3321

Current conditions
[icon]  68 °F · Mostly cloudy
        Station KSEA · Observed 14:20 UTC

This Afternoon
[icon]  72 °F · Mostly cloudy
        Wind S 10 mph

Tonight
[icon]  54 °F · Chance of showers
        Wind SW 5 mph
…
```

Each card contains a `Row` with an `Image` beside a flexible `Column` of text. Bind the current image to the observation’s `properties.icon` and each forecast image to that period’s `icon`. Use the NWS image URLs as supplied. Reserve a consistent square for each image. Let descriptions wrap on narrow screens.

If an icon is missing or fails to load, keep the text visible. Avoid a duplicate screen reader announcement when the adjacent text already describes the image.

The example values are illustrative. Show the observation time because station reports can arrive late. Never substitute a forecast for an observation. Show the localized period name, temperature and unit, short forecast, wind direction, and wind speed.

The normal result is **one observation card followed by 14 forecast cards**: day and night for seven days. Preserve NWS order and names, including partial periods such as “Tonight.” Use at most 14 periods. If NWS returns fewer, show the available periods without inventing missing ones.

### Settings

Show a **Language** picker and a **Dark mode** toggle above an **About** section.

Offer **English** and **Español**. Keep both names in their own language. Default to English until the user selects a language. Save an explicit choice as `en` or `es` under `weather.language.v1`. Apply it immediately across the app and restore it on startup, including direct visits.

Start in `System` mode and follow platform appearance changes. After the first change, store `light` or `dark` under `weather.theme.v1`. Apply the choice through the session to the drawer, pages, and sheet. Restore it on startup, including direct visits. If storage fails, keep the change for this session and explain that it did not save.

Credit NWS and use the Basic Catalog `openUrl` action for the HTTPS link. Explain forecast coverage and the difference between station observations and forecasts. Describe local storage for labels, coordinates, weather reports, language, and theme. Explain that NWS receives the selected coordinates and that location links contain coordinates but no labels.

### Localization

Use the existing Rust label pattern and `set_language_tag`. Supply translated labels to the drawer and custom controls, including the sheet. Use the active language for control-owned text. Keep English and Spanish labels together in typed Rust structures. Include drawer entries, page titles, buttons, field labels, validation errors, loading and empty states, accessibility labels, and About text. Preserve user-entered labels.

- Keep the observation time zone visible. Keep route IDs and NWS request coordinates independent of the display language. Device language discovery, regional formatting, localized input parsing, and a new localization framework are [deferred](../TODO.md).
- Derive forecast headings from each period’s `startTime` and `isDaytime`. Use the location’s time zone from `properties.timeZone`, not the device time zone. For example, show “Tonight” or “Esta noche” for the current night.
- Translate common `textDescription` and `shortForecast` values locally. For example, map “Mostly cloudy” to “Mayormente nublado.” If the app has no match, show the original English text unchanged. Do not send text to a translation service.
- Rebuild card text from the original weather values. A language change must not trigger a weather request.

## Data and ownership

### Startup and navigation

Run application initialization before selecting a route, even on a deep link. Initialize saved locations and restore both preferences. An explicit path takes precedence over the saved startup route.

Use `ctx.app` and `ctx.app_mut` for state shared across routes. Keep drafts and validation errors on the page. Back restores the destination, not an earlier copy of application preferences.

### Saved locations and first launch

Use Tertium's [storage API](user/system-api.md) with the app key `weather.locations.v1`. The Web host uses namespaced `localStorage`. On iOS, use the host's app-private storage. Keep platform calls out of the pages.

Store one ordered array of `SavedLocation` records. Each record has an optional label, latitude, and longitude. Derive its stable ID from the coordinates using the deep link format. Keep weather reports separate from the list. Never persist sheet drafts.

On first launch, including launch from a deep link, initialize the list only if the locations key is absent. Save these five records in order without a network request:

| Label | Latitude | Longitude |
| --- | ---: | ---: |
| Seattle | 47.6062 | -122.3321 |
| Los Angeles | 34.0522 | -118.2437 |
| Chicago | 41.8781 | -87.6298 |
| New York | 40.7128 | -74.0060 |
| Miami | 25.7617 | -80.1918 |

When the user deletes the last location, write `[]` instead of removing the key. Never restore deleted cities on restart. A failed read or invalid record does not mean the key is absent. Show Retry on Home and block changes until initialization succeeds. Storage errors must not prevent a valid deep link from loading weather.

For Save and Delete, write the proposed list before changing the displayed rows. Prevent overlapping writes. On failure, preserve the previous list and explain that the change did not save.

### Persistent weather cache

Cache each saved location under `weather.report.v1.<locationId>` through the same storage API. This uses `localStorage` on Web and app-private storage on iOS. Keep unsaved deep links in session memory only. Delete a saved location’s cache when removing the record.

Store the original observation and forecast fields needed by the cards, including icon URLs, timestamps, and the location time zone. Do not store translated strings or image bytes. Track retrieval and expiry separately for each section. Use NWS freshness headers when available. Otherwise, treat the section as stale on the next visit.

Show cached data immediately, including after restart. Refresh only missing or expired sections. Mark stale data with its last update time. If a refresh fails, retain the previous section with a warning and Retry. Do not present expired forecast periods as upcoming weather. A failed cache write must not hide a successful response. Ignore corrupt cache entries without changing saved locations.

### Weather requests

Keep the NWS client and response types in the sample, separate from page models. Use [Tertium's async I/O pattern](user/async-io.md) with `reqwest`, browser fetch on Web, and a shared Tokio runtime on native targets. Request GeoJSON for weather data.

NWS requires an identifying `User-Agent`. Set this exact header on native requests from the app’s HTTP client:

```http
User-Agent: Tertium github.com/Pettibyte/tertium-ui/
```

Use the platform default for renderer-managed images and the browser default on Web. Fetch data and icons directly without a proxy.

1. When a section needs data, request `https://api.weather.gov/points/{latitude},{longitude}`. Send coordinates, not the local label or ID.
2. Follow `properties.forecast` for the day/night forecast. Map `properties.periods` to the forecast list. Do not use `forecastHourly`.
3. Independently, follow `properties.observationStations`. Use the first station in the distance-ordered list. Request `/stations/{stationId}/observations/latest` from the same API.
4. Show the station name and ID, observation time, icon, description, temperature, relative humidity, dew point, and wind when available. Convert temperature and dew point to Fahrenheit and wind speed to mph. Use the reported units. Show wind direction as a localized compass direction. Omit missing fields and their separators. Never replace a null measurement with zero or a forecast value.

Give the observation and forecast separate loading, success, and error states. Show each result as soon as it arrives. An empty station list must not hide the forecast. A missing forecast link must not hide a valid observation. Show an unavailable message for an empty result.

If NWS has no coverage for the point, explain this and offer Home. For network or service failures, offer Retry without deleting the location. Ignore late results after navigation or a newer request. Do not poll.

## Implementation and deletion of old samples

1. **Verify the Basic Catalog.** Use the [conformance checklist](../tests/basic-catalog/checklist.md) for all 18 components and 14 functions, including `openUrl`. Resolve integration gaps before retiring the compiler’s component allowlist. Keep these tests independent of Weather.
2. **Complete framework support.** Separate initialization from route selection. Add session-wide theme changes, localized drawer and control labels, and the adaptive Tertium sheet.
3. **Build and test Weather.** Implement the picker, Settings, deep links, cards, and persistent cache. Use an injectable weather source with deterministic responses and a local image server for offline host tests. Check live NWS access separately.
4. **Delete the old samples.** Delete `samples/approval-list`, `samples/portfolio`, `samples/validation-form`, and `samples/http-trial`, including their screenshots and sample-specific tests. Do not archive them or keep copies as fixtures. Git history is the recovery path.
5. **Update dependents in the same change.** Retarget the `samples/ios-probe` test harness and Web journeys to Weather. Delete obsolete journeys. Update CLI tests, scripts, CI, README instructions, and active documentation. Keep Weather as the only sample app.

## Acceptance checks

- On Web and iOS, start offline with empty storage. Verify all five cities in order. Delete one, restart, then delete all and restart. Neither restart restores deleted cities.
- Add two locations, restart, delete the first, and open the second. Verify the coordinates sent to NWS. Test Cancel, invalid coordinates, duplicates, storage failures, and keyboard focus.
- Open a link to an unsaved location on first launch and while the app runs. Reload on Web. Verify the link does not change the saved list. Reject invalid links without network requests.
- Open location A, select Español and dark mode, then open B. Return to A with Back. Verify the new preferences in the drawer, sheet, errors, Settings, and cards. Restart through a deep link. Repeat for English and light mode.
- Test a translated condition and an unknown English phrase. Test “Esta noche” when the device and location have different calendar dates.
- Restart offline with cached reports for A and B. Check that fresh data needs no weather requests. Expire only one section, fail its refresh, and verify the stale warning. Test a corrupt entry, quota failure, and deletion.
- With a complete fixture, verify 15 cards and their 15 corresponding images. Test missing and broken icons, a short forecast starting at night, null values, units, and observation time.
- Fail each weather request separately. Verify that the other section stays usable. Open another location during a slow request. The old result must not appear.
- Run generated host tests without live NWS access. Check live data, icons, and native request headers separately. Verify that a clean checkout builds without the deleted samples.
