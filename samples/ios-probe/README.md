# iOS renderer probe

`RendererProbe` sends the shared wire fixtures in `tests/session/fixtures/`
to the upstream SwiftUI renderer. It does not use the Rust session.

The Xcode project also runs UI tests against the Weather app built by `ttm`.
`run-generated-tests.sh` builds and installs `samples/weather`, serves the
NWS fixtures and icons from `fixture-server.py` on a local port, and runs
`ProbeTests/WeatherUITests.swift` against that server. The harness and the
suite share the fixed port 4398 because the Xcode test runner does not inherit
the harness environment. The tests use the simulator seams:
`--tertium-simulator-path` injects a deep link, `--tertium-simulator-write-error`
injects a storage failure, and the `TERTIUM_NWS_BASE` environment variable
redirects the app's NWS source. The source-base override is a test seam; it is
inert on devices.

The probe and tests do not ship in generated apps.

See [iOS test commands](../../hosts/apple/README.md) to run the probe and the
generated app tests. See [iOS status](../../specs/iOS-Status.md) for the
results.