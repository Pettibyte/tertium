# TODO

- [ ] Provide an optional Tertium HTTP client with a shared Rust API. Use browser Fetch on Web and a native client such as `reqwest` on iOS. Keep HTTP dependencies out of apps that do not use the library. Compare compressed WASM size and verify status codes, response headers, JSON decoding, and error handling against the Weather sample.

- [ ] Add `ttm build web --release` for production Web builds. Evaluate size-focused Cargo settings, strip remaining WASM symbol and producer metadata before Vite hashes the assets, and keep development builds debuggable. Compare raw, gzip, and Brotli sizes, build time, and runtime performance. Enable `wasm-opt` only if it improves transfer size and passes validation and browser tests. See [current Cargo controls](docs/user/build-and-deploy.md#reduce-the-webassembly-download).

- [ ] Evaluate loading WASM by page or route when a large app demonstrates a startup bottleneck. Compare a single optimized module with a small initial module and deferred route modules. Measure initial download, startup time, first navigation latency, and duplicated dependencies. Verify deep links and shared session state. Keep a single module by default unless the measurements justify splitting.

- [ ] Design and validate portable localization beyond the existing `languageTag` mechanism (deferred from Weather, G11). Expose ordered device language preferences. Define locale negotiation, regional fallbacks, typed translation keys, missing-message checks, and plural rules. Evaluate Fluent and ICU4X, including WASM size and native integration. Test localized number and coordinate input, dates, time zones, units, accessibility, and runtime language changes across hosts. Verify English and Spanish regional variants before adopting a framework API.

- [ ] does our json parser support jsonc? Both A2UI pages and `tertium.json`. Can .t.json interchange with .t.jsonc?
- [ ] Session Faults -- failure is hard, effectively restarting the app. Need to see how this works in practice and if it is likely to happen.