# Windows target v2: host-owned control catalogs

Status: Windows x64 preview tested on `winui3`. See [the v2 test results](windows-status.md#v2-host-owned-catalogs) for evidence and open platform checks. This plan supersedes the adapter placement and verification instructions in [windows-target.md](windows-target.md). The historical section of the status record describes the superseded build.

## Goal and ownership

Generated Windows apps must render Basic, Tertium, and application-defined controls through the public A2UI 1.0 API. The renderer supplies Basic. Each control package supplies its portable catalog and native implementations. The compiler connects them in the generated host, as it does for Apple and web.

Keep the Windows bridge, session loop, project generator, and host services. Change only what the new integration requires. FlexBox stays out of scope.

## Renderer review and dependency boundary

The tested renderer pin is `d7750c31f6faa0784c9bf0716397213a931fb130`. Commit `9a2503c1` added public event dispatch. Commit `7e531abc` expanded schema support. The final guide update at `d7750c31` changes documentation only. Use a project-local `Directory.Build.rsp` to apply the renderer’s `JsonEverything.targets` to restore and build. Otherwise .NET 10 tries to restore the sibling’s .NET 11 targets.

The [getting started guide](../../openclaw-windows-node/docs/a2ui/v1.0/getting-started.md#use-a-source-project-instead) now describes both NuGet and source builds. Keep the existing `ProjectReference` to `../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/A2UI.WinUI.csproj`. Do not add a package reference alongside it.

The [source build](../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/README.md#build-from-source) requires `json-everything` at `13fe1f8f63cfc878650efa0c6951c5b74b438d93`. The local sibling checkout matches that revision. For another location, set `JsonEverythingRoot` to the absolute checkout path before starting the build or IDE.

Treat both dependencies as read-only. Do not edit either checkout, copy renderer sources into Tertium, or use internal APIs. A change to the renderer pin requires human approval. Record both full revisions for each test run.

## Phase 1: Establish the renderer baseline

- [x] Confirm the tested renderer and schema dependency revisions before building. Record both revisions and the actual `ProjectReference` in `specs/windows-status.md`. Identify `41d19a09` as the superseded experimental build.
- [x] Remove the unsupported Windows claim for the Tertium catalog from `crates/tertium-compiler/support/renderers.json`. Mark only tested capabilities as verified.
- [x] Run the Basic-only `samples/windows-probe` scenario and the Rust validation session. Exercise creation, editing, action delivery, model updates, and removal.

Exit: the unmodified renderer runs the Basic session through the existing Windows bridge. No result depends on the old renderer-side adapters.

## Phase 2: Make the portable catalog compatible

- [x] Import the actual compiler output through `Catalog.FromJson` in a Tertium-owned consumer test. Pass only the wire catalog, without private compiler metadata.
- [x] In `crates/tertium-controls/src/contract.rs`, add `discriminator: {"propertyName":"component"}` to `$defs.anyComponent`. Keep its `oneOf` references.
- [x] Keep `minLength: 1` on `NamedAction.name`. WinUI now supports it. Test a one-character name and rejection of the empty string.
- [x] Run shared schema and web tests against the portable definition.
- [ ] Run the Apple regression tests on macOS. The Windows machine cannot run them.

Exit: WinUI imports the generated catalog without relaxing validation. Existing consumers accept the same document and reject invalid examples.

## Phase 3: Prove runtime action delivery

Use the public `ComponentNode.TryDispatchEvent` on the UI thread for events constructed during an interaction. The renderer copies context as literal data and supplies the mounted surface and component IDs. Reserve `InvokeAsync` for actions declared in a component property. Its metadata argument is not event context.

The renderer’s `Tests/WinUI.Tests/ComponentNodeTests.cs` covers denied disclosure, peer refusal, stale nodes, and equivalence with authored events. These tests stop at the renderer peer. The following tests must reach the Tertium session.

- [x] Use a small consumer fixture to exercise the new public API before building the full controls. Keep the existing renderer peer and Rust session path.
- [x] In `hosts/windows/Host/MainWindow.xaml.cs`, return the actual dispatcher enqueue result from `ForwardingPeer.TrySend` instead of unconditional success. A true result means queued, not processed by Rust.
- [x] Test a refused enqueue and a page change before queued delivery. Never assign an old event to the new page instance.
- [x] Send the same action for two distinct rows. Assert that Rust receives the correct `row_id` for each. Send a dismissal with `{}` as its context.
- [x] Assert the action name, source component, surface, and active page instance. Reject stale or denied actions without forwarding them to Rust.

Exit: the tests demonstrate both event shapes through the normal host policy. No control calls Rust directly or substitutes metadata for context.

## Phase 4: Generate Windows catalog registrations

- [x] Follow `crates/tertium-compiler/src/generate/ios.rs` and `hosts/apple/Sources/ControlRegistry.swift`. Pass the extracted control packages to `crates/tertium-compiler/src/generate/windows.rs`.
- [x] In `crates/tertium-compiler/src/controls.rs`, separate the external renderer reference from package source validation. A missing Windows implementation must fail with the catalog, component, and path.
- [x] Use one self-contained C# file per builder. For example, `Badge.cs` declares a file-scoped namespace and a class named `Badge` with `static FrameworkElement Build(ComponentNode node)`. The generator prefixes the namespace for each entry to avoid collisions between packages.
- [x] Include the catalog documents and package-owned C# sources in the generated project. Generate typed builder references and bind them to imported declarations with `Catalog.FromJson` and `WithComponent` or the equivalent public overload.
- [x] In `hosts/windows/Host/MainWindow.xaml.cs`, supply `BasicCatalog.V1` and the generated catalogs to `VersionOneHost.Catalogs` before the first surface. An explicit list replaces the Basic default.
- [x] Preserve `catalogId` and component-level `@catalogId`. Do not merge the catalogs or hardcode Tertium control names in the host or generator.
- [x] Test an independent control package with a Basic component on the same surface. Test missing sources and incomplete registrations. Use an isolated fixture until all three Tertium builders exist.

Exit: a generated app renders an independent custom control alongside Basic. Production registration requires a builder for every declared component. Do not enable partial rendering to pass the tests.

### Implementation rules for the next three controls

Place C# builders in `crates/tertium-controls` and update the corresponding `windows` paths in `src/lib.rs`. Replace tests that expect paths inside OpenClaw. Use a focused consumer test for each control before starting the next. Do not publish the full catalog until all three pass.

Create a fresh view for each `ComponentNode`. Use `Props.Observe` for values and `ObserveChildren` for child views. Remove native handlers through `OnDispose` and stop pending work when `Lifetime` ends.

## Phase 5: VisibilityContainer

- [x] Match [the web control](../hosts/web/src/react/visibility.tsx). Hide the child without replacing the surface or clearing bound data.
- [x] Test initially hidden and initially visible children in a real window. Toggle both ways and inspect layout, focus movement, and retained edits.

Exit: a hidden child occupies no layout space and cannot retain input focus. Showing the child restores its content without a surface reset.

## Phase 6: DataGrid

- [x] Render the bound grid model with ordered columns and stable row IDs. Match cells by field ID and observe model updates.
- [x] Dispatch the selected action with `node.TryDispatchEvent(name, new JsonObject { ["row_id"] = row.Id })`. Use the stable ID from the bound model.
- [x] Exercise multiple named actions across two rows. Reorder the rows and repeat the test. Assert the selected `row_id` in Rust rather than the visual index.

Exit: the grid updates in a real window, and each action reaches Rust once with the correct name and row identity.

## Phase 7: Sheet

- [x] Present the child in a WinUI flyout or overlay. Observe `open`, `dismissible`, the title, and the dismissal label. Rust owns the open state.
- [x] For an allowed user dismissal, call `node.TryDispatchEvent(dismissalName)`. The omitted context becomes `{}`. Do not close locally on queue acceptance.
- [x] Test allowed and blocked dismissal, a controller veto, and a controller-driven close. Return focus to the opener on close.
- [x] Register the complete Tertium catalog through the generated path. Run all three controls together in `samples/windows-probe` without renderer-side fixtures.

Exit: an allowed dismissal sends one named request with empty context. A controller-driven close sends none. All three controls pass in the same consumer assembly.

## Phase 8: Run generated Weather on Windows

- [x] Generate Weather with `ttm build windows` against the tested pin. Use the existing screens and fixtures without hand edits to generated files.
- [x] Exercise navigation, adding and removing saved locations, offline states, and storage restoration after restart. Inspect visibility changes and sheet focus in a real window.
- [x] Repeat the independent grid test for behavior that Weather does not exercise. Record actual results and any manual checks still open.

Exit: the generated app completes the Weather journey with separate Basic and Tertium catalogs. The control tests cover all three adapters.

## Phase 9: Publish verified support

- [x] Update `crates/tertium-compiler/support/renderers.json` with the tested renderer version and commit. List Basic and Tertium together only after the integration tests pass.
- [x] Update `specs/windows-status.md`, the earlier plan, and user-facing support claims. Distinguish historical results from evidence for the tested pin.
- [x] Record test commands, results, outstanding limitations, and the exact dependency revision. Confirm that Tertium work made no changes to the renderer checkout.

Exit: the manifest, documentation, and repeatable test results describe the same Windows build. If a required test fails, keep the affected support claim open.
