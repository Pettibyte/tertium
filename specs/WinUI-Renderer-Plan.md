# WinUI 3 renderer plan

**Status:** Proposal. No Windows build or conformance run yet. The [v1 design](Tertium-Design.md) calls for a Windows prototype, not a Windows release target.

**First decision:** Can a native WinUI window run the unchanged Validation Form, apply a Rust validation update, and keep the editor intact? Prove this before funding a full Basic Catalog implementation. Treat Tertium sample support and broader A2UI conformance as separate milestones.

## 1. Audit the behavior, not just the widget names

The local `/workspaces/a2ui` checkout is at Tertium’s [schema pin](../vendor/a2ui/README.md), `fdf652cb827c4b12b5a331e99fbd8c5e0555a256`. Use it for the specification, conformance cases, and comparable source. Record the source commit or package hash for each reference build. The React, SwiftUI, and Flutter package pins are separate from the schema pin. See [Renderer candidates](Renderer-Candidates.md).

| Audit pass | Starting points | Output |
| --- | --- | --- |
| Runtime | `typescript/core/web_core`, `swift/core`, `dart/a2ui_core` | Pseudocode for message order, node identity, scoped bindings, validation, action dispatch, and disposal |
| Native adapter | React `src/node-view.tsx` and v1.0 controls, SwiftUI `ComponentNodeView.swift` and `BasicCatalog`, Flutter `node_view.dart` and `catalog/basic` | Property defaults, write-back types, event timing, focus, and accessibility behavior |
| Tests | React `adapter_conformance.test.tsx`, SwiftUI `AdapterConformanceTests.swift`, Flutter `adapter_conformance_test.dart` | Case IDs, real interaction paths, and known skips or differences |
| Tertium | Shared `.t.json` screens, [Web tests](../hosts/web/tests/), and [iOS probe tests](../samples/ios-probe/ProbeTests/) | Windows workflow tests with no changes to shared screens |

Start with the pinned catalog’s `components` and `functions` maps. Inventory every property, default, and variant. For each mapping, record the WinUI API, wire type, write-back rule, keyboard behavior, accessibility mapping, case IDs, and support status. Use `planned`, `verified`, or `deferred`, with evidence for each verified row. Use the specification to resolve conflicts. Record unresolved differences instead of copying the behavior of one renderer. Preserve upstream notices if code is reused.

### Control mapping to test

The pinned Basic Catalog defines 18 controls. This table names candidates, not verified support.

| A2UI control | WinUI candidate | Main check |
| --- | --- | --- |
| `Text`, `Image`, `Icon` | `TextBlock`, `Image`, `FontIcon` or `PathIcon` | Text variants and Markdown scope, image fit, and icon names without a one-to-one glyph |
| `Row`, `Column` | `StackPanel` for simple cases, `Grid` or a small panel for weighted layout | Preserve the axis, child order, alignment, and weight. Do not turn rows into responsive columns. |
| `List` | `ScrollViewer` and panel first. Evaluate `ItemsRepeater` for virtualization. | Independent row scope, insert and reorder behavior, and focus on interactive children |
| `Card`, `Divider` | `Border` and native theme resources | Card content and divider axis |
| `Button` | `Button` with child content | Inferred label, explicit label override, and exactly one action with current context |
| `TextField` | `TextBox` or `PasswordBox` | Preserve string bindings in every variant. Test numeric input, IME, caret, selection, and error announcements. |
| `CheckBox`, `ChoicePicker` | `CheckBox`, `RadioButtons` or `ComboBox`, checkbox group for multiple selection | Boolean checkbox values and string-array picker values, even for single selection |
| `Slider`, `DateTimeInput` | `Slider`, `DatePicker` and `TimePicker` | Step divisions, empty values, ISO 8601 write-back, and bounds |
| `Tabs`, `Modal` | `TabView` or a tab selector, `ContentDialog` | Selection and content lifetime, focus entry and return, dismissal |
| `Video`, `AudioPlayer` | `MediaPlayerElement` | Source changes, controls, load errors, and release on disposal |

Map accessible labels, descriptions, and live regions to native UI Automation properties and events. Test the automation tree and check actual speech with Narrator. Keep A2UI accessibility hiding separate from Tertium `VisibilityContainer`, which changes layout and moves focus.

## 2. Prove the architecture on Windows

Start with C# and WinUI 3 on x64 in an unpackaged probe. Pin .NET, Windows SDK, Windows App SDK, MSBuild, and the Rust target. Use a Windows build lane and an interactive Windows desktop for real UI input. Prove both before assigning parallel work.

- **A2UI runtime:** Start with a plain .NET library. It owns surface state, JSON Pointer, bindings, validation, node resolution, and action envelopes. Check existing core implementations for reuse, but do not add a JS or Flutter runtime just to reuse a renderer. Keep the library free of WinUI and Rust dependencies.
- **WinUI adapter:** Create and update native controls on the UI thread. Keep control identity for surviving nodes. Write user edits through the resolved binding. Do not echo programmatic updates as user edits. Resolve action context at activation time, in the clicked node’s scope. Remove subscriptions when nodes leave the tree.
- **Tertium host:** Start with a fixture session. Then add a Windows DLL bridge to `tertium-session` using the [iOS ABI](../hosts/ios/bridge/tertium_ios.h) as a reference. Specify version negotiation, buffer ownership, and close semantics. The host translates actions and applies session batches. Keystrokes stay local. Rust owns business validation.

## 3. Reuse the conformance cases as executable contracts

The upstream suite is a corpus, not a Windows test executable. Fetch the pinned tree or the fixtures and their dependencies. Read YAML 1.2 without changing the source cases. The runner calls production APIs, drives operations in order, and compares actual results with the upstream expectations.

| Lane | First suites | Evidence |
| --- | --- | --- |
| Runtime, no window | `data_model`, `message_processor_v1_0`, `validator_v1_0`, `node_resolution`, `actions` | Model values, stable node identity, scoped writes, lifecycle, errors, and outbound envelopes |
| WinUI adapter, XAML test app | `adapter_conformance`, `accessibility` | Actual control hierarchy, validation, layout and accessibility state, and teardown |
| Interactive Windows | Tertium sample tests and selected upstream interactions | Real keyboard and pointer input, focus and selection, UI Automation tree, and manual Narrator results |

Add functions, expressions, multi-catalog cases, and renderer-side end-to-end cases as the supported subset grows. Legacy wire versions, agent inference, and RPC are not first-milestone work. Keep them visible as exclusions, not passes.

Start with `single_message_v10_surface_render` and `two_way_binding_control_write_updates_dependents`. Add `scoped_binding_write` and `dispatch_time_event_context` before the repeated-row tasks. At this pin, the YAML files contain 22 adapter, 7 accessibility, and 32 node-resolution cases. Generate the inventory from the files rather than using counts from the upstream README.

Write upstream JSONL case records and run the upstream comparer in CI. Use corpus filters for the declared scope. Fail on zero cases, unknown operations or assertions, and missing records. Keep a reviewed skip list with a reason and owner per case. Treat fixture incompatibilities separately from renderer defects. Never loosen production validation to satisfy a test fixture.

## 4. Build the worker loop before the worker pool

Give each worker one ticket, one worktree, and explicit file ownership. A ticket names its schema entries, reference files, cases, exact command, expected behavior, and stop condition. One maintainer owns runtime interfaces, the control registry, coverage changes, and merge order.

Provide one proposed entry point, `scripts/test-winui.ps1`, with `core`, `build`, `adapter`, and `desktop` modes. Each run records the commit, tool versions, case ID, exit code, and expected versus actual result. Save build logs and test results. For UI errors, save the screenshot, automation tree, and outbound action trace. The desktop lane runs one UI job per desktop session. A missing or locked desktop is an infrastructure error, not a skip or pass.

Workers run the smallest failing test first. They run the full relevant lane before handoff. Use isolated output directories and deterministic fixtures. Give each ticket a time limit and a retry limit. Start with three iterations that produce no new evidence before returning a blocker. A retry can diagnose a flaky test, but it does not erase the first error. Workers cannot change the oracle, skip list, dependencies, or CI gates to get a pass. Review and merge one change at a time. Run the combined suite at the merge point.

## 5. Milestones and handoff gates

| Milestone | Exit evidence |
| --- | --- |
| **Windows preflight** | A clean checkout builds a native window. One unattended job opens it and interacts with a control on the intended Windows runner. A deliberate test error produces a nonzero exit and useful artifacts. |
| **Fixture form** | The unchanged [Validation Form](../samples/validation-form/) opens. Typing `AB` and submitting emits the existing action fixture, apart from the timestamp. Apply the existing `/status` patch. Check the same field instance, draft, caret, and focus. Test patch-time focus separately from the focus change that a real click causes. |
| **Rust form** | The same form sends the action to Rust. `AB` gives an error and `ABC` succeeds. Check selection retention and a polite Narrator announcement. A shared label change appears after rebuild without a host edit. |
| **Tertium samples** | Add the generated starter and `VisibilityContainer`. Click two Approval List rows and check distinct resolved payloads. Then run Portfolio with `ChoicePicker`, `DataGrid`, and `PerformancePlot`. Track routes, storage, and lifecycle as host work. Publish verified controls in `crates/tertium-compiler/support/renderers.json` only after the compiler and generated host enforce the same subset. |
| **Broader catalog** | Decide whether to fund controls beyond the samples. Report passed, failed, and deferred cases by feature. Make a separate decision on packaging, ARM64, and Windows release support. |

The first parallel tickets are the source audit, Windows preflight, and one headless fixture runner. After the Rust form passes, assign separate control families, native accessibility tests, and Tertium host integration. Do not ask multiple workers to invent the renderer interfaces at the same time.

## Sources

- [Pinned A2UI conformance suites](https://github.com/a2ui-project/a2ui/tree/fdf652cb827c4b12b5a331e99fbd8c5e0555a256/conformance)
- [Pinned A2UI conformance harness guide](https://github.com/a2ui-project/a2ui/blob/fdf652cb827c4b12b5a331e99fbd8c5e0555a256/conformance/conformance_harness_implementation_guide.md)
- [Microsoft: Test WinUI apps](https://learn.microsoft.com/en-us/windows/apps/develop/testing/)
- [Microsoft: Interactive agents for desktop UI tests](https://learn.microsoft.com/en-us/azure/devops/test/run-automated-tests-from-test-hub?view=azure-devops)
