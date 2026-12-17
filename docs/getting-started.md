---
title: "Getting started"
nav_order: 10
---

# Getting started

Start with one screen and preview it in a browser. The same project can also build iOS and macOS apps. You do not need to set up an HTTP server or an identity provider to start.

> The development CLI is `ttm`. See the [README](https://github.com/Pettibyte/tertium/blob/main/README.md#hello-world-example) for the current Web workflow. This guide also describes planned features.

## Prerequisites

- **Rust.** The stable toolchain builds the `ttm` CLI and your app. Tertium is pre-alpha, so install the CLI from a Tertium checkout: `cargo install --locked --path crates/tertium-compiler`.
- **Node.js and npm.** `ttm dev web` and `ttm build web` generate a Vite project and install its dependencies with `npm ci`.
- **Xcode on macOS.** Required for `ttm build ios` and `ttm build macos`.

## 1. Create a project

Start in a directory where the Tertium CLI is available. Run:

```console
$ ttm new my-app
Created my-app/
```

Open `my-app/` in an editor. Use it to check the project and preview Web changes. For an iOS or macOS build, use a Mac or a macOS CI runner with Xcode.

The starter project contains:

```text
my-app/
├── .gitignore
├── Cargo.toml
├── tertium.json
├── src/
│   └── lib.rs
└── app/
    ├── index.t.json
    └── index.t.rs
```

`Cargo.toml` defines the Rust package and its dependencies. `tertium.json` configures the Tertium app. The `app/` directory contains screens and their controllers. The two `index` files define the home screen at `/`. The starter controller explicitly declares `PageAccess::Public`. The starter `tertium.json` selects the Web target only.

## 2. Configure the app

Open `tertium.json`. This example enables all four client targets and puts the home screen in the drawer:

```json
{
  "name": "My App",
  "targets": ["web", "android", "ios", "macos"],
  "android": { "applicationId": "com.example.myapp" },
  "ios": { "bundleId": "com.example.myapp" },
  "macos": { "bundleId": "com.example.myapp" },
  "drawer": [
    { "route": "/", "label": "Home" }
  ]
}
```

| Field | What it does |
| --- | --- |
| `name` | Sets the app display name. |
| `targets` | Lists the client targets to build. Use `["web"]` to start with Web only. |
| `android.applicationId` | Sets the Android app ID. Required if `android` is selected. |
| `ios.bundleId` | Sets the iOS bundle ID. Required if `ios` is selected. |
| `macos.bundleId` | Sets the macOS bundle ID. Required if `macos` is selected. |
| `drawer` | Lists the pages in the app menu, in order. Each `route` must match an existing page with no required path parameters. |

Replace the example IDs before shipping a native app. Add a drawer entry after you create its page. A route does not need a drawer entry to be linkable. See [Navigation](navigation.md) for drawer entries and deep links, and the [manifest reference](tertium.json.md) for every supported field. Route paths come from filenames, and access policies stay on the Rust controllers. See [Routing](routing.md) and [Sign in and protect a page](auth.md).

### Add a link domain later

For shared HTTPS links, add `links` at the top level of the manifest. For example: `"links": { "origin": "https://my-app.example.com" }`. The origin is the public HTTPS web address: the `https` scheme and a host, with no path, query, fragment, or credentials. Leave `links` out for local preview.

The origin and app IDs tell Tertium which site and mobile apps to associate. The manifest does not make the association active. The app team must publish the association files for its signed builds on that domain.

Keep signing credentials, session secrets, and deployment secrets out of `tertium.json`. An [optional HTTP server](http-server.md) has its own build and runtime configuration.

## 3. Open the preview

From the project root, run:

```console
$ ttm check
Checked 1 screen(s)

$ ttm dev web
...
  VITE v7.3.8  ready in 99 ms

  ➜  Local:   http://localhost:3000/
  ➜  Network: http://172.16.0.4:3000/
```

The `...` marks the WASM and npm output of the first run, which also installs dependencies and can take a minute.

Open the Local URL. Edit the text in `app/index.t.json` and check that the preview updates. You do not need to edit a generated platform project. Tertium watches your app sources and refreshes the preview as you edit. If you change `tertium.json`, add or remove pages, or change a control catalog, restart `ttm dev web`.

Next, [create your first page](pages.md) or [build and deploy the starter app](build-and-deploy.md).
