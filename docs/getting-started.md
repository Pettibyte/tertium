# Getting started

Start with one screen and preview it in a browser. The same project can also build Android and iOS apps. You do not need to set up an HTTP server or an identity provider to start.

> The development CLI is `ttm`. See the [README](../../README.md#try-the-development-cli) for the current Web workflow. This guide also describes planned features.

## 1. Create a project

Start in a directory where the Tertium CLI is available. Run:

```console
$ ttm new my-app
Created my-app/
```

Open `my-app/` in the generated devcontainer. Use it to check the project, preview Web changes, and build for Android. For an iOS build, use a Mac or a macOS CI runner with Xcode.

The starter project contains:

```text
my-app/
├── .devcontainer/
│   └── devcontainer.json
├── Cargo.toml
├── tertium.json
├── src/
│   └── lib.rs
└── app/
    ├── index.t.json
    └── index.t.rs
```

`Cargo.toml` defines the Rust package and its dependencies. `tertium.json` configures the Tertium app. The `app/` directory contains screens and their controllers. The two `index` files define the home screen at `/`. The starter controller explicitly declares `PageAccess::Public`.

## 2. Configure the app

Open `tertium.json`. This example enables all three client targets and puts the home screen in the drawer:

```json
{
  "name": "My App",
  "targets": ["web", "android", "ios"],
  "android": { "applicationId": "com.example.myapp" },
  "ios": { "bundleId": "com.example.myapp" },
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
| `drawer` | Lists the pages in the app menu, in order. Each `route` must match an existing page with no required path parameters. |

Replace the example IDs before shipping a native app. Add a drawer entry after you create its page. A route does not need a drawer entry to be linkable. See [Navigation](navigation.md) for drawer entries and deep links. Route paths come from filenames, and access policies stay on the Rust controllers. See [Routing](routing.md) and [Sign in and protect a page](auth.md).

### Add a link domain later

For shared HTTPS links, add `links` at the top level of the manifest. For example: `"links": { "origin": "https://my-app.example.com" }`. The origin is the public Web address, with no path. Leave `links` out for local preview.

The origin and app IDs tell Tertium which site and mobile apps to associate. The manifest does not make the association active. The app team must publish the association files for its signed builds on that domain.

Keep signing credentials, session secrets, and deployment secrets out of `tertium.json`. An [optional HTTP server](http-server.md) has its own build and runtime configuration.

## 3. Open the preview

From the project root, run:

```console
$ ttm check
Checked 1 screen(s)

$ ttm dev web
Web preview: http://localhost:3000
Watching app/ for screen changes
```

Open `http://localhost:3000`. Edit the text in `app/index.t.json` and check that the preview updates. You do not need to edit a generated platform project.

Next, [create your first page](pages.md) or [build and deploy the starter app](build-and-deploy.md).
