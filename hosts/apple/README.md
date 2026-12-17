# Apple host renderer checks

The shell in `Sources/` is one source set for the iOS and macOS targets; the
macOS generated app builds from the same files. See [iOS status](../../specs/iOS-Status.md)
and [macOS status](../../specs/macos-status.md) for test results and screenshots. The [Simulator probe and UI tests](../../samples/ios-probe/) live under `samples/ios-probe/`. The probe sends the shared wire fixtures in `tests/session/fixtures/` to the upstream SwiftUI renderer. The Xcode project also runs the Weather UI tests against the app built by `ttm`. The probe itself does not link the Rust app.

## Run the renderer core tests

Use Xcode 26.2 or later with Swift 6.2. The core tests use the renderer fixtures and the shared batches in `tests/session/`.

From the repository root on a Mac, run:

```sh
swift test --package-path hosts/apple --force-resolved-versions
```

## Run the Simulator probe

List the available Simulator devices with `xcrun simctl list devices available`. Set `SIMULATOR_UDID` to the ID of an iPhone with an installed iOS runtime. Set `RESULT_PATH` to a new path ending in `.xcresult`.

From the repository root on the Mac, run:

```sh
xcodebuild \
  -project samples/ios-probe/RendererProbe.xcodeproj \
  -scheme RendererProbe \
  -destination "platform=iOS Simulator,id=$SIMULATOR_UDID" \
  -resultBundlePath "$RESULT_PATH" \
  -parallel-testing-enabled NO \
  -onlyUsePackageVersionsFromResolvedFile test
```

Xcode can prompt for trust for the pinned dependencies' build plugin or macro. Review the dependency pins before granting trust. On a small VM, limit build concurrency with `-jobs 2`.

Use `xcrun xcresulttool export attachments --path "$RESULT_PATH" --output-path screenshots` to extract test screenshots. The probe renders the fixtures in strict validation mode, so an invalid message fails the probe instead of disappearing. Neither the probe nor the Weather suite checks VoiceOver speech.

## Run the generated iOS tests

On Apple silicon, run `rustup target add aarch64-apple-ios-sim`. On Intel, run `rustup target add x86_64-apple-ios`.

Boot an iPhone Simulator. Run this command from the repository root:

```sh
bash samples/ios-probe/run-generated-tests.sh "$SIMULATOR_UDID" /tmp/tertium-ios-results
```

The script builds `samples/weather`, installs its Simulator bundle, serves the NWS fixtures and icons from `fixture-server.py` on a local port, and runs the Weather XCUITest suite against that server. The suite never touches live NWS: the `TERTIUM_NWS_BASE` simulator seam redirects the app's weather source to the fixtures. It exports screenshots from `WeatherIOS.xcresult`.

The host treats inactive and background scenes as non-foreground. Even a short interruption can trigger the foreground hook. A sequence fault stops the session before the next write. Restart discards unsaved edits. An earlier submission might already have succeeded.

To build one sample, install `ttm` from this checkout. From the sample directory, run `ttm check` and `ttm build ios`. The app is `dist/ios/TertiumApp.app`. The build uses the Simulator architecture of the Mac and does not sign for physical devices.

If `links.origin` is present, set `TERTIUM_APPLE_APPLICATION_IDENTIFIER` to the Apple application identifier, including its prefix. The CLI writes `TertiumApp.entitlements` under `.tertium/hosts/ios/`. It writes `apple-app-site-association` under `dist/ios/.well-known/`. These files do not establish OS association. That check requires a signed app on a physical device and a published association file.
