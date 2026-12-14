# AndroidX A2UI 1.0.0-alpha03 audit

**Decision: build a small Android host probe before forking AndroidX.** Alpha03 cannot start any shared sample unchanged through its JSON parser. It already has the Compose controls and state engine for Validation Form and most of Approval List. Portfolio also needs two Tertium controls. The magnitude of the work depends more on the sample than on the `alpha03` label.

## Evidence

I compared 192 Kotlin entries against the seven published source archives in `/workspaces/a2ui-1.0.0-alpha03/` and verified their recorded hashes. I also ran `audit/Audit.java` against `classes.jar` from the published model and engine AARs on JDK 17. The Gson adapter supplies tokens without changing the input. No Android app build, emulator run, or TalkBack test was done.

- **All seven unchanged `.t.json` screens fail** with `Unsupported protocol version: 1.0. expected: [v0.9, v0.9.1]`. `A2uiJsonMessageParser` validates the version before dispatching the body.
- **Changing only the version label passes parsing for all seven but does not load a screen.** The old `A2uiCreateSurfaceMessage` cannot store inline `components` or `dataModel`. `parseCreateSurface` skips both. It retains the 1.0 catalog URL. The stock catalog advertises the v0.9 URL, and `A2uiCoreSurfaceActor` only aliases v0.9.1 to v0.9. With the stock catalog, the actor rejects the 1.0 URL. Despite its name, `A2uiBasicCatalogV1` explicitly documents that 1.0 support is planned.
- **Alpha03 already supports typed engine intake.** `A2uiMessageProcessor.processMessage` accepts public message objects directly. A host can validate the original 1.0 screen and construct create, initial model, and component messages. It can map only the supported properties and leave the sample files unchanged. It must preserve updates and report features it cannot represent. It does not need to loosen the published parser or advertise general 1.0 support.
- **Binding and accessibility are separate changes.** The JVM probe verified that `A2uiCoreDynamicEvaluatorImpl` treats `@path` as a literal map. The old schema and Compose `bindUpdater` also expect bare `path`. Do not rename every `path` key: model patches and `ChildList` templates use bare `path` in both formats. The old accessibility contract handles labels and descriptions, but `MaterialA2uiBasicCatalogV1Text` has no live-region mapping. A Text adapter can add Compose live-region semantics; verify actual announcements with TalkBack.

## Distance by sample

| Sample | What alpha03 can reuse | Remaining work for an Android pass |
| --- | --- | --- |
| [Validation Form](../samples/validation-form/) (one screen) | Material `Column`, `TextField`, `Button`, and `Text`. The field writes to Compose-backed state. The engine resolves event context and accepts an isolated `/status` patch. | Shared intake, Rust session bridge, and polite announcements. Submit `AB`, append `C`, and resubmit. Verify both messages and that focus and selection remain intact. |
| [Approval List](../samples/approval-list/) (four screens) | Same controls plus native `List`. `bindChildReferences` instantiates list rows with a per-item path. | **Row clicks need a scope fix.** The displayed label resolves relative to `/rows/<index>`, but `A2uiComponentScopeImpl.dispatchAction` forwards the action without the row path. `A2uiCoreSurfaceActor.handleAction` resolves context from `/`. The JVM evaluator probe returned `laptop-42` for `id` in row scope and null from root. This is source evidence for the click path, not an emulator reproduction. Preserve row scope or resolve context in the component before dispatch. Also test protected navigation, timer and retry behavior, persisted filters, and saved startup routes through the Android host. |
| [Portfolio](../samples/portfolio/) (two screens) | Native text, buttons, lists, and `ChoicePicker`. The picker already reads and writes `List<String>` and defaults to single selection. This matches the Rust `Vec<String>` contract; the earlier string-versus-list concern is not supported by the source. | Implement Compose `DataGrid` and `PerformancePlot`. Alpha03 routes each surface through one catalog, not component-level `@catalogId`. A host can register a composite catalog for the two known catalogs and reject ambiguous names. Test localized updates, draft preservation, holding navigation, and plot/grid behavior. |

`samples/ios-probe` is a Swift/Xcode harness, not a fourth shared app. Its generated-app UI tests give Android a useful reference for expected behavior.

## Recommended proof

1. Build one Compose Activity around AndroidX `A2uiSurface` and the Material catalog. Feed it the original Validation Form screen through typed intake. Wire the real Rust app session and use native Compose widgets.
2. Add Approval List next. Test clicking both rows, not just seeing their labels. The engine `A2uiActionInterceptor` returns a transformed action or null, **not `Unit`**. It cannot recover the row path once Compose has dropped it. A component-level hook or a small scope patch is the point to test.
3. Add the two Portfolio controls and a catalog registration strategy. Keep unsupported features explicit. Do not treat a successful parser or one screen as a pass for the sample suite.

The repository has no Android host or `ttm build android` path. The devcontainer provides the Android SDK, Gradle, and an emulator image. AndroidX intake and Tertium host integration are separate pieces of work.

Sources: [AndroidX release notes](https://developer.android.com/jetpack/androidx/releases/a2ui), [model sources](https://dl.google.com/dl/android/maven2/androidx/a2ui/a2ui-model/1.0.0-alpha03/a2ui-model-1.0.0-alpha03-sources.jar), [engine sources](https://dl.google.com/dl/android/maven2/androidx/a2ui/a2ui-engine/1.0.0-alpha03/a2ui-engine-1.0.0-alpha03-sources.jar), [Compose runtime sources](https://dl.google.com/dl/android/maven2/androidx/a2ui/compose/compose-runtime/1.0.0-alpha03/compose-runtime-1.0.0-alpha03-sources.jar), [Compose UI sources](https://dl.google.com/dl/android/maven2/androidx/a2ui/compose/compose-ui/1.0.0-alpha03/compose-ui-1.0.0-alpha03-sources.jar), and [Material3 sources](https://dl.google.com/dl/android/maven2/androidx/compose/material3/material3-a2ui/1.0.0-alpha03/material3-a2ui-1.0.0-alpha03-sources.jar).
