# Weather sample

Weather uses the same Rust page controllers and A2UI screens on the Web, iOS, and macOS. It shows the latest observation from a nearby station and up to seven days of forecasts from the US National Weather Service (NWS).

## Run on the Web

From `samples/weather` in the devcontainer, run:

```sh
ttm check
ttm build web
ttm dev web
```

Open the local URL that `ttm` prints. The Web build writes the bundle to `dist/web/`.

1. On **Home**, select **Seattle** to load live weather. Home itself makes no weather requests.
2. Open `/locations/476062_-1223321` on the same server. This link opens the same report without using the picker.
3. Return to **Home** and select **Add**. Enter latitude and longitude, then select **Save**. The label is optional.
4. In the navigation drawer, open **Settings**. Select English or Spanish, then select **Apply language**. Detailed forecasts keep the original NWS text.

The app follows the system theme until you use the dark mode button. The button then switches between light and dark.

## Run on macOS

From `samples/weather` on a Mac with Xcode, run:

```sh
ttm check
ttm build macos
```

The app is `dist/macos/TertiumApp.app`. It runs directly on macOS; there is no Simulator step. The build reads the shared Apple host shell from `hosts/apple/Sources`. Because this sample declares `links.origin`, the build also needs `TERTIUM_APPLE_APPLICATION_IDENTIFIER` in `TEAMID.org.tertium.weather` form and writes association files under `dist/macos/.well-known/` and `.tertium/hosts/macos/`. See [the Apple host checks](../../hosts/apple/README.md) for test commands.

## Follow a location through the code

Each `.t.json` file defines a screen and binds controls to the model and actions in its `.t.rs` controller. [tertium.json](tertium.json) enables startup initialization and lists Home and Settings in the drawer.

1. **Startup.** [src/lib.rs](src/lib.rs) restores the language, theme, and saved locations before the first page opens. Only a missing list triggers the five starter cities. An empty list stays empty. If the list cannot load, Home offers **Retry** and blocks edits. Valid location links still work.
2. **Home (`/`).** [app/index.t.rs](app/index.t.rs) validates the coordinates in the Add sheet. Save and Delete update the displayed list only after storage confirms the write. The app never saves unfinished drafts.
3. **Location (`/locations/[locationId]`).** [The location controller](app/locations/%5BlocationId%5D.t.rs) uses the same ID for picker selections and links. [src/store.rs](src/store.rs) rounds each coordinate to four decimal places and encodes the pair as signed integers in ten-thousandths of a degree. For example, `47.6062, -122.3321` becomes `476062_-1223321`. The app rejects duplicate pairs. Opening a link does not add a location.
4. **Report.** The controller asks [src/weather.rs](src/weather.rs) to open a report or retry one section. The service checks the cache and uses [src/nws.rs](src/nws.rs) to look up the forecast and station URLs. It requests the forecast and station list in parallel, then gets the latest observation from the first station. The controller applies each `Update` to the page model as it arrives. Retrying one section leaves the other request running.
5. **Display.** [src/time.rs](src/time.rs) uses the offsets in NWS timestamps for forecast headings. [src/labels.rs](src/labels.rs) supplies interface text and translations for known weather conditions. [app/settings.t.rs](app/settings.t.rs) controls the language, theme, and cache.

## Read current conditions

The current conditions card shows the station name, identifier, and observation time when available. It displays temperature, humidity, dew point, wind direction, and wind speed only when the station reports them. Some stations supply measurements without an icon or description. The app leaves those fields out rather than using forecast data.

## Storage and offline use

The app uses browser `localStorage` on the Web and app-private storage on iOS and macOS. The list and preferences use `weather.locations.v1`, `weather.language.v1`, and `weather.theme.v1`.

For saved locations, the app stores reports under `weather.report.v2.<locationId>`. For other links, reports stay in session memory. Links reveal coordinates but contain no labels. The app does not send labels to NWS.

[src/cache.rs](src/cache.rs) tracks the observation and forecast separately. The page shows cached data first and omits forecast periods that have ended. It requests only missing or expired sections. Without a `Cache-Control: max-age` value, the app tries to refresh that section on the next visit. The cache contains icon URLs, not image files. Icons may not appear offline.

In **Settings**, **Clear cached weather data** clears the session cache and tries to remove each saved report. If the app cannot read the location list or remove a report, it warns that cleanup was incomplete. Saved locations and preferences stay unchanged.

## Build for iOS

On macOS with Xcode, run this command from `samples/weather`:

```sh
TERTIUM_APPLE_APPLICATION_IDENTIFIER=TERTIUM012.org.tertium.weather ttm build ios
```

The identifier and `https://weather.example.com` are placeholders. For Universal Links, use your signing identifier and domain. Publish the generated `apple-app-site-association` file on that domain. See the [sample specification](../../docs/weather-sample.md) for deployment requirements.

## Offline tests

Run `ttm check` before `cargo test` in `samples/weather`. The session tests use the page registry that `ttm check` generates.

The Rust tests, [Web journey](../../hosts/web/tests/weather.mjs), and [iOS simulator suite](../ios-probe/run-generated-tests.sh) use [fixtures](fixtures/) instead of live NWS responses. The Rust tests exercise page actions and storage. The host suites exercise the rendered app through browser request interception or a local simulator fixture server.
