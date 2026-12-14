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

### Add location modal

Use Add as the `Modal` trigger. Put labeled text fields and **Cancel** and **Save** actions in its content.

- **Label** (optional): allow a local name such as “Office.” Always show the coordinates, even with a label.
- **Latitude** and **Longitude** (required): accept signed decimal degrees with the selected locale’s decimal separator. Show an example and explain that west longitude is negative.
- Keep the draft as text so users can enter a minus sign or decimal point. On Save, reject blank, nonnumeric, or nonfinite values. Latitude must be within −90 to 90 and longitude within −180 to 180, inclusive.
- Round valid coordinates to four decimal places for display, comparison, and NWS requests. Reject duplicate pairs. Show errors beside the fields and keep the draft open.

Save appends the location in entry order. Close the modal only after storage confirms the write. Cancel and dismissal discard the draft. Return focus to Add when the modal closes. Saving does not require NWS coverage.

### Location deep links

Use the same typed route for a picker selection and an incoming HTTPS link. For example, `https://weather.example.com/locations/476062_-1223321` opens Seattle at `47.6062, -122.3321`. The domain is a placeholder.

Encode latitude first, then longitude, as signed integers in ten-thousandths of a degree. Separate them with `_`. Use one Rust type to format and parse `locationId`. Reject malformed or out-of-range values before any NWS request. Show “Invalid location” and a Home action.

A valid link works without a saved record, even after deletion or on another device. Use the local label if available. Otherwise, show the coordinates. Opening a link does not add the location to the list. Back from a picker selection returns to Home. The drawer also provides Home on direct entry.

Serve the Web app at location paths so a browser reload preserves the route. Configure iOS Universal Links for `/locations/*` on the deployment domain. Publish the `apple-app-site-association` file there. Without an associated installation, the same URL opens on the Web.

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

Offer **English** and **Español**. Keep both names in their own language. Until the user chooses a language, follow the device language. Use Español for Spanish locales and English otherwise. Save an explicit choice as `en` or `es` under `weather.language.v1`. Apply it immediately across the app and restore it on startup, including direct visits.

Start with the platform appearance. After the first change, store `light` or `dark` under `weather.theme.v1`. Apply the choice immediately to the drawer, pages, and modal. Restore it on startup, including direct visits. If storage fails, keep the change for this session and explain that it did not save.

Credit and link to NWS. Explain forecast coverage and the difference between station observations and forecasts. Describe local storage for labels, coordinates, language, and theme. Explain that NWS receives the selected coordinates and that location links contain coordinates but no labels.

### Localization

Use Tertium’s localization support for app text. Keep English and Spanish translations under the same typed message keys. Include drawer entries, page titles, buttons, field labels, validation errors, loading and empty states, accessibility labels, and About text. Preserve user-entered labels.

- Format dates, times, numbers, and weather units for the selected locale. Keep the observation time zone visible. Keep route IDs and NWS request coordinates independent of the display locale.
- Derive forecast headings from each period’s `startTime` and `isDaytime`. Use the location’s time zone from `properties.timeZone`, not the device time zone. For example, show “Tonight” or “Esta noche” for the current night.
- Translate common `textDescription` and `shortForecast` values locally. For example, map “Mostly cloudy” to “Mayormente nublado.” If the app has no match, show the original English text unchanged. Do not send text to a translation service.
- Keep the original NWS values in memory so a language change can update the cards without another request.

## Data and ownership

### Saved locations and first launch

Use Tertium's [storage API](user/system-api.md) with the app key `weather.locations.v1`. The Web host uses namespaced `localStorage`. On iOS, use the host's app-private storage. Keep platform calls out of the pages.

Store one ordered array of `SavedLocation` records. Each record has an optional label, latitude, and longitude. Derive its stable ID from the coordinates using the deep link format. Do not store weather, NWS URLs, or modal drafts.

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

### Weather requests

Keep the NWS client and response types in the sample, separate from page models. Use [Tertium's async I/O pattern](user/async-io.md) with `reqwest`, browser fetch on Web, and a shared Tokio runtime on native targets. Request GeoJSON for weather data.

NWS requires an identifying `User-Agent`. Set this exact header on native NWS requests, including image requests:

```http
User-Agent: Tertium github.com/Pettibyte/tertium-ui/
```

Browsers control the `User-Agent` for fetch and image requests. Do not rely on a Web app override. Verify direct browser access to data and icons. If NWS requires the exact identifier on Web, use a same-origin proxy that sets it upstream.

1. On entry, request `https://api.weather.gov/points/{latitude},{longitude}`. Send coordinates, not the local label or ID.
2. Follow `properties.forecast` for the day/night forecast. Map `properties.periods` to the forecast list. Do not use `forecastHourly`.
3. Independently, follow `properties.observationStations`. Use the first station in the distance-ordered list. Request `/stations/{stationId}/observations/latest` from the same API.
4. Map the station ID, timestamp, `icon`, `textDescription`, and temperature to the current card. Convert Celsius observations to Fahrenheit using the reported unit. Treat null measurements as unavailable, not zero.

Give the observation and forecast separate loading, success, and error states. Show each result as soon as it arrives. An empty station list must not hide the forecast. A missing forecast link must not hide a valid observation. Show an unavailable message for an empty result.

If NWS has no coverage for the point, explain this and offer Home. For network or service failures, offer Retry without deleting the location. Ignore late results after navigation or a newer request. Do not poll.

## Implementation and deletion of old samples

1. **Check framework support.** Run a live lookup on both hosts. Check native headers, remote images, modal dismissal, row actions, and independent weather updates. Verify runtime language and [theme](user/themes.md) changes and incoming links. Identify any missing host support before building the pages.
2. **Build the picker and Settings.** Implement first-launch storage, the drawer, the modal, and the typed location route. Test offline changes and direct visits.
3. **Build the weather view.** Use small NWS response and image fixtures for repeatable tests. Connect the live client after the page handles partial results and failures.
4. **Delete the old samples.** Delete `samples/approval-list`, `samples/portfolio`, `samples/validation-form`, and `samples/http-trial`, including their screenshots and sample-specific tests. Do not archive them or keep copies as fixtures. Git history is the recovery path.
5. **Update dependents in the same change.** Retarget the `samples/ios-probe` test harness and Web journeys to Weather. Delete obsolete journeys. Update CLI tests, scripts, CI, README instructions, and active documentation. Keep Weather as the only sample app.

## Acceptance checks

- On Web and iOS, start offline with empty storage. Verify all five cities in order. Delete one, restart, then delete all and restart. Neither restart restores deleted cities.
- Add two locations, restart, delete the first, and open the second. Verify the coordinates sent to NWS. Test Cancel, invalid coordinates, duplicates, storage failures, and keyboard focus.
- Open a link to an unsaved location on first launch and while the app runs. Reload on Web. Verify the link does not change the saved list. Reject invalid links without network requests.
- Start with a Spanish device locale. Switch to English, restart through a deep link, and switch back to Español. Check the drawer, modal, errors, Settings, and weather cards. Verify that switching languages makes no weather requests.
- Test a translated condition and an unknown English phrase. Check date, time, number, and unit formatting. Test “Esta noche” when the device and location have different calendar dates.
- Toggle dark mode, inspect the drawer, modal, and cards, then restart through a deep link. Verify the saved appearance. Repeat for light mode.
- With a complete fixture, verify 15 cards and their 15 corresponding images. Test missing and broken icons, a short forecast starting at night, null values, units, and observation time.
- Fail each weather request separately. Verify that the other section stays usable. Open another location during a slow request. The old result must not appear.
- Run generated host tests without live NWS access. Check live data, icons, and native request headers separately. Verify that a clean checkout builds without the deleted samples.
