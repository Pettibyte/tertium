# Windows status

This document records test evidence for the Windows work in the [Windows target plan](windows-target.md). A local run does not establish signed-distribution support, ARM64, or accessibility behavior.

## Decision record

Windows is a target built on the existing WinUI 3 A2UI renderer from the OpenClaw checkout, consumed through a local project reference. There is no NuGet package, so the build couples to a sibling checkout. The full rationale and the phase plan live in [windows-target.md](windows-target.md). The earlier `WinUI-Renderer-Plan.md` proposal is stale and removed; it predates finding the OpenClaw renderer to build upon.

## Test environment

- Windows host `Travis-Omnibook`, build 26300 (MINGW64 shell), x64.
- rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1.
- .NET SDK 10.0.405.
- Tertium checkout: branch `winui3` at `057d6b210f7f1e961d5141fa5600e62035db3407`.
- Renderer checkout: `../openclaw-windows-node`, branch `a2ui-1.0` at `f26b43afa7af53874799289198ab8d99453a27a4`. This is the baseline the project reference couples to; record every later renderer-side change here.
- The devcontainer is not available for this work; every check below runs on the host.

## Phase 0 — Host verification and compiler target support

Status: build and compiler items passed on 2026-12-19 on the host.

`cargo build -p tertium -p tertium-compiler -p tertium-controls -p tertium-macros -p tertium-control-macros -p rating-controls -p tertium-session` finished clean on the host (42s dev profile).

Compiler changes on branch `winui3`:

- `crates/tertium-compiler/src/project.rs`: `"windows"` added to the target whitelist. No manifest identity key; the first pass is one unpackaged app.
- `crates/tertium-compiler/src/generate/release.rs`: the matched-build check canonicalizes both sides of the manifest-path comparison. Cargo reports paths without the `\\?\` prefix on Windows, which previously made every local build read as a second checkout.
- Test `accepts_windows_target` added to `crates/tertium-compiler/tests/discovery.rs`; it passes.

Test results on the host:

- `cargo test -p tertium-compiler --test starter`: 2 passed. These failed on `main` before the release-path fix, confirming the fix unblocks `ttm check` on this host.
- `cargo test -p tertium -p tertium-session -p tertium-controls`: all passed.
- `cargo test -p tertium-compiler --test discovery`: 9 passed, 4 failed. The 4 failures (`rejects_invalid_segments`, `rejects_colliding_rust_types_and_reports_both_sources`, `rejects_equivalent_routes_and_reports_both_files`, `rejects_duplicate_unknown_and_invalid_control_mappings`) fail identically on `main`: they create filenames that are illegal on Windows. Pre-existing, recorded, not fixed.

Open checks:

- [ ] `specs/windows-status.md` environment block finalized once the renderer commit is first consumed by a build (Phase 1).
- [ ] `ttm check` end to end on a scratch app with `"targets": ["windows"]` (rides with Phase 3's probe session app).

Checks still open by later phases: everything in Phases 1 through 5 of the plan.