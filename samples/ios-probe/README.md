# iOS renderer probe

`RendererProbe` sends the files in `samples/validation-form/fixtures/` to the upstream SwiftUI renderer. It does not use the Rust session.

The Xcode project also runs UI tests against apps built by `ttm`. These tests drive the generated starter, Approval List, and Portfolio. `tests/extend-starter.py` adds the conditional fields, list, and external rating control to a temporary starter. The probe and tests do not ship in generated apps.

See [iOS test commands](../../hosts/ios/README.md) to run the probe and the generated app tests. See [iOS status](../../docs/iOS-Status.md) for the results.
