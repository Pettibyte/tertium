---
title: "tertium.json reference"
nav_order: 165
---

# tertium.json

`tertium.json` sits in your project root and configures the Tertium app. Every `ttm` command reads it before doing any work. The manifest is strict: unknown fields are rejected, so a typo fails with a clear error instead of being ignored.

The manifest does not describe pages. Route paths come from filenames under `app/`, and access policies stay on the Rust controllers. See [Routing](routing.md) and [Sign in and protect a page](auth.md).

## Full example

```json
{
  "name": "My App",
  "targets": ["web", "ios", "macos"],
  "android": { "applicationId": "com.example.myapp" },
  "ios": { "bundleId": "com.example.myapp" },
  "macos": { "bundleId": "com.example.myapp" },
  "initialize": true,
  "startup": true,
  "lifecycle": true,
  "drawer": [
    { "route": "/", "label": "Home" }
  ],
  "links": { "origin": "https://my-app.example.com" },
  "theme": {
    "mode": "system",
    "light": { "primary": "#2455A4", "onPrimary": "#FFFFFF" },
    "dark": { "primary": "#A9C7FF", "onPrimary": "#102544" },
    "textScale": 1.0,
    "density": "comfortable"
  }
}
```

Every field except `name` and `targets` is optional. The example above shows the complete shape, not a required configuration. `ttm new` writes a minimal manifest that selects the Web target only.

## Fields

### `name`

Type: string. Required. The app display name. It must not be empty.

### `targets`

Type: array of strings. Required. Lists the client targets to build: `web`, `android`, `ios`, and `macos`. The list must not be empty and must not repeat a target.

The current development CLI builds `web`, `ios`, and `macos`. `ttm build web` and `ttm dev web` require `web` in the list, `ttm build ios` requires `ios`, and `ttm build macos` requires `macos`. Declaring `android` records the intent and validates the app ID; the CLI does not build it yet.

### `initialize`

Type: boolean, default `false`. When `true`, your app defines `async fn initialize(ctx: tertium::StartupContext<App>)` in `src/lib.rs`. The callback runs once per session, before any route resolves, including visits from a deep link. It delays the first page, so keep it fast and avoid network requests. See [Initialize the app before routing](app-lifecycle.md#initialize-the-app-before-routing).

### `startup`

Type: boolean, default `false`. When `true`, your app defines `async fn startup(ctx: tertium::StartupContext<App>) -> Option<Route>` in `src/lib.rs`. The callback selects a saved route only when no link supplied a destination. On a cold start, Tertium resolves the destination in this order: an incoming deep link, the saved route, then the default route.

### `lifecycle`

Type: boolean, default `false`. When `true`, your app defines `fn lifecycle(app: &mut App, event: tertium::Lifecycle)` in `src/lib.rs`. The callback receives `Foregrounded` and `Backgrounded` transitions through the session queue. The Web host emits them from browser visibility changes. See [App lifecycle](app-lifecycle.md).

### `drawer`

Type: array of objects, default empty. Lists the pages in the app menu, in order. Each entry has a `route` and a `label`.

| Key | Rules |
| --- | --- |
| `route` | The literal route of an existing page with no required path parameters. |
| `label` | The display text. Must not be empty. |

A route does not need a drawer entry to be linkable. See [Navigation](navigation.md).

### `android`

Type: object, optional. Contains one key:

| Key | Rules |
| --- | --- |
| `applicationId` | The Android app ID. Required, and must not be empty, when `android` is a target. |

### `ios`

Type: object, optional. Contains one key:

| Key | Rules |
| --- | --- |
| `bundleId` | The iOS bundle ID. Required, and must not be empty, when `ios` is a target. |

### `macos`

Type: object, optional. Contains one key:

| Key | Rules |
| --- | --- |
| `bundleId` | The macOS bundle ID. Required, and must not be empty, when `macos` is a target. |

### `links`

Type: object, optional. Contains one key:

| Key | Rules |
| --- | --- |
| `origin` | The public HTTPS web address for shared links: the `https` scheme and a host, with no path, query, fragment, or credentials. |

The origin and the app IDs tell Tertium which site and apps to associate. The manifest does not make the association active. Your team must publish the association files for its signed builds on that domain. When `links.origin` is set, `ttm build ios` and `ttm build macos` write the association file to `dist/ios/.well-known/apple-app-site-association` or `dist/macos/.well-known/apple-app-site-association` and the signing entitlements under `.tertium/hosts/`, and need `TERTIUM_APPLE_APPLICATION_IDENTIFIER` set to `TEAMID.bundleId`. Leave `links` out for local preview.

### `theme`

Type: object, optional. Shell and control tokens for the whole app.

| Key | Rules |
| --- | --- |
| `mode` | `system`, `light`, or `dark`. Omission leaves appearance selection to the platform. |
| `light`, `dark` | A palette for each appearance, with `primary` and `onPrimary` as `#RRGGBB` colors. The pair must have at least 4.5:1 contrast. |
| `textScale` | A finite positive multiplier for the base text size, where supported. |
| `density` | `comfortable` or `compact`. Changes control spacing while preserving usable targets, where supported. |

Omit `theme` to use platform defaults. See [Theme your app](themes.md) for runtime changes and screen usage.

## Rules the compiler enforces

These checks run on every `ttm` command, before any build step:

- Unknown fields in the manifest, in `drawer` entries, or in `theme` objects are rejected.
- `name` and `targets` are required, and `targets` must not be empty, contain duplicates, or name an unknown target.
- `android.applicationId` and `ios.bundleId` are required when their target is selected, and must not be empty.
- Every `drawer` route must name an existing page without path parameters, and every label must not be empty.
- `links.origin` must be an HTTPS origin without a path, query, fragment, or credentials.
- `theme` colors must be `#RRGGBB` with at least 4.5:1 contrast, and `textScale` must be a finite positive number.

Keep signing credentials, session secrets, and deployment secrets out of `tertium.json`. An [optional HTTP server](http-server.md) has its own build and runtime configuration.