# Build and deploy

Use one Tertium project to build a Web app, an Android app, and an iOS app. If your project has HTTP endpoints, build the server separately.

> See the [README](../../README.md#try-the-development-cli) for current `ttm` commands. Native builds and the server build in this guide are planned.

## Check and preview your app

From the project root, run these commands in the devcontainer:

```console
$ ttm check
Checked 3 screens and 2 HTTP endpoints

$ ttm dev web
Web preview: http://localhost:3000
Watching app/ for screen changes
```

`check` validates screen definitions, Rust bindings, route conflicts, and access declarations. The Web preview refreshes after you change a `.t.json` file. Rebuild the native apps to check their layout and behavior. The Web preview does not start the optional HTTP server.

## Diagnose session errors

If your app ignores an action or stops a session, enable diagnostics at build time. Run one of these commands from your project root:

```sh
TERTIUM_SESSION_DIAGNOSTICS=1 ttm dev web
TERTIUM_SESSION_DIAGNOSTICS=1 ttm build web
TERTIUM_SESSION_DIAGNOSTICS=1 ttm build ios
```

For Web, open the browser console. For the iOS Simulator, build on a Mac and open the Xcode debug console.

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

On a Mac with Xcode and signing credentials, run:

```console
$ ttm build ios --release
iOS archive: dist/ios/my-app.xcarchive
```

If you develop on Linux, run the same iOS command on your Mac or macOS CI runner. Check out the same commit there and copy back the archive. Tertium does not provide a remote build service. Use your normal store tooling to upload the Android App Bundle or distribute the iOS archive.

## Deploy the Web app

Publish the contents of `dist/web/` to your static host. Serve `.wasm` files as `application/wasm`.

**Prefer a server rewrite.** For client routes such as `/locations/476062_-1223321`, serve `index.html` with HTTP 200 without redirecting the browser. Exclude assets, server endpoints, and `/.well-known/` from the rewrite.

**GitHub Pages:** For a project site at `https://owner.github.io/tertium-ui/`, build with the repository path:

```sh
TERTIUM_WEB_BASE=/tertium-ui/ ttm build web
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
