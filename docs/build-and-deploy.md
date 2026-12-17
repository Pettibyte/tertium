---
title: "Build and deploy"
nav_order: 60
---

# Build and deploy

Use one Tertium project to build a Web app, an Android app, an iOS app, and a macOS app. If your project has HTTP endpoints, build the server separately.

> See the [README](https://github.com/Pettibyte/tertium/blob/main/README.md#hello-world-example) for current Web, iOS Simulator, and macOS commands. The Android build, the signed iOS release, and the server commands in this guide are planned.

## Check and preview your app

From the project root, run these commands in the devcontainer:

```console
$ ttm check
Checked 3 screen(s)

$ ttm dev web
...
  VITE v7.3.8  ready in 99 ms

  ➜  Local:   http://localhost:3000/
  ➜  Network: http://172.16.0.4:3000/
```

`check` validates screen definitions, Rust bindings, route conflicts, and access declarations. The Web preview refreshes after you change a `.t.json` file. Rebuild the native apps to check their layout and behavior. The Web preview does not start the optional HTTP server.

## Diagnose session errors

If your app ignores an action or stops a session, enable diagnostics at build time. Run one of these commands from your project root:

```sh
TERTIUM_SESSION_DIAGNOSTICS=1 ttm dev web
TERTIUM_SESSION_DIAGNOSTICS=1 ttm build web
TERTIUM_SESSION_DIAGNOSTICS=1 ttm build ios
TERTIUM_SESSION_DIAGNOSTICS=1 ttm build macos
```

For Web, open the browser console. For the iOS Simulator, build on a Mac and open the Xcode debug console. For macOS, run the app binary from a terminal to see the diagnostics.

```text
[Tertium] Session 7: rejected WrongPage
[Tertium] Session 7: fatal InvalidPatch — session stopped
```

- `rejected` means the session ignored the input and can accept more events.
- `fatal` means the session stopped. Restart the app session to continue.

If the session fails to open, the message has no session ID. Diagnostics never include event payloads or model values.

Diagnostics are off by default. Before distribution, unset the variable and rebuild the app. Changing the environment at launch does not change a compiled build.

## Build the apps

Build the Web bundle and a signed Android release:

```console
$ ttm build web
Web bundle: dist/web/

$ ttm build android --release
Android App Bundle: dist/android/my-app.aab
```

Use `ttm build android` without `--release` to get a debug APK for testing. Supply Android release signing credentials through your build environment. Tertium generates the platform projects during the build. You can inspect them, but you do not edit them to release the app.

On a Mac with Xcode, `ttm build ios` builds the app for the iOS Simulator:

```console
$ ttm build ios
iOS Simulator app: dist/ios/TertiumApp.app
```

For a signed release, run on a Mac with Xcode and signing credentials:

```console
$ ttm build ios --release
iOS archive: dist/ios/my-app.xcarchive
```

If you develop on Linux, run the same iOS command on your Mac or macOS CI runner. Check out the same commit there and copy back the archive. Tertium does not provide a remote build service. Use your normal store tooling to upload the Android App Bundle or distribute the iOS archive.

## Build the macOS app

On a Mac with Xcode, run `ttm build macos` from the project root:

```console
$ ttm build macos
macOS app: dist/macos/TertiumApp.app
```

The manifest must select the `macos` target and set a non-empty `macos.bundleId`. The build also needs an index page at `/`. Tertium builds the Rust library for the Mac's architecture and links it into the app.

Generated apps run on macOS 14 or later. The build uses an ad-hoc signature, so you do not need a developer account. The target does not include signed distribution or notarization yet.

## Reduce the WebAssembly download

`ttm build web` already uses Cargo's release profile for Rust. The CLI does not yet accept `ttm build web --release`. You can tune Cargo for one Web build without changing your native builds or project files.

First, run `ttm build web` and record the size and gzip size of the `.wasm` file. Then run this command from the same app directory in a POSIX shell:

```sh
CARGO_PROFILE_RELEASE_OPT_LEVEL=z \
CARGO_PROFILE_RELEASE_LTO=fat \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
CARGO_PROFILE_RELEASE_STRIP=symbols \
ttm build web
```

`z` favors smaller code over execution speed. `fat` enables link-time optimization across crates. A single code generation unit lets Rust optimize more code together but reduces compilation parallelism. Stripping symbols removes most function names and makes stack traces harder to read.

Compare the `.wasm` sizes in both build reports. Test startup and common actions in a browser before you adopt these settings. Builds can take longer, and smaller files do not always compress better. To restore your usual settings, run `ttm build web` without the overrides.

These settings affect Rust compilation, not the JavaScript renderer. The current CLI disables the separate `wasm-opt` pass. Cargo profile settings cannot enable it.

## Deploy the Web app

Publish the contents of `dist/web/` to your static host. Serve `.wasm` files as `application/wasm`.

**Prefer a server rewrite.** For client routes such as `/locations/476062_-1223321`, serve `index.html` with HTTP 200 without redirecting the browser. Exclude assets, server endpoints, and `/.well-known/` from the rewrite.

**GitHub Pages:** For a project site at `https://owner.github.io/my-app/`, build with the repository path:

```sh
TERTIUM_WEB_BASE=/my-app/ ttm build web
```

For a site at the domain root, omit `TERTIUM_WEB_BASE`. Include the generated `404.html` in the deployment. GitHub Pages serves this copy of the app at the requested URL when no file matches. The browser still receives HTTP 404, but the app can open the route. The deployment prefix applies to assets and browser history, not to Rust routes. Test a direct visit and a reload on a nested route.

## Build and deploy the optional server

Build the [HTTP server](http-server.md) for the operating system and architecture of your deployment host. For example, build on Linux x86-64 for a Linux x86-64 host:

```console
$ ttm build server --release
HTTP server (Linux x86-64): dist/server/my-app-server
```

Copy `dist/server/my-app-server` to the host. Supply secrets and other runtime settings in the server environment. Start the executable under a process manager. For a local check, run it directly:

```console
$ ./dist/server/my-app-server --listen 127.0.0.1:8080
HTTP server: http://127.0.0.1:8080

$ curl --fail http://127.0.0.1:8080/api/time
{"current_time":"2026-04-10T15:04:05Z"}
```

Run `curl` in a second terminal. In production, put the server behind an HTTPS reverse proxy. To serve the app and API from one origin, forward `/api/` to the server and serve the Web bundle for client routes. If you override an endpoint path, forward that path too.

Open `/api/time` on the deployed site to check routing. If the app has a session verifier, sign in and check `/api/whoami`. Tertium builds and serves the endpoint. Your app still owns identity and sessions.
