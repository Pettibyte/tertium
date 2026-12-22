# Windows media host allowlist

Status: implemented and verified. The Weather sample renders live NWS icons in its current-condition and forecast cards on Windows; see the implementation brief's revision note below and `specs/windows-screenshots/weather-images-live.png`.

## Background

The Weather sample renders its condition icons on Web but not on Windows. The cause is renderer policy, not session behavior. The WinUI renderer (A2UI.WinUI, consumed in place from the sibling `openclaw-windows-node` checkout per [windows-target](windows-target.md)) gates every remote media URL behind a `MediaResolver` built from a `MediaPolicy`: the resolver requires an `https:` scheme and an allowed host, and rejects everything else with a logged reason and a null image source. The renderer's v1.0 documentation gives a host two ways to configure this:

- `A2UIRouter.Create` with a `MediaPolicy`. `AllowedHosts` names exact hosts — no schemes, ports, paths, wildcards or userinfo. The resolver validates each name at construction and throws on a policy that mixes hosts with `AnyPublicHttps`.
- `A2UIRouter.CreateWithResolver` with a caller-owned `MediaResolver`, for a host that adds allowed hosts at runtime through `AllowHost`.

`MediaPolicy.AnyPublicHttps` allows arbitrary HTTPS hosts. The app owner accepts the risk of tracking and data disclosed in URLs. Images still require public addresses, and Windows resolves audio and video hosts separately, so a playback host can still reach a private network.

Neither Windows host — the dev host in `hosts/windows/Host` nor the generated host in `.tertium/hosts/windows` — supplies a policy, so the allowlist ships empty and every icon URL (`https://api.weather.gov/icons/...`, passed through as supplied from NWS) is blocked.

The other three targets do not gate at all beyond scheme sanitization: the Web renderer emits a plain `<img>` after `sanitizeMediaUrl` in `@a2ui/web_core`, and the macOS and iOS SwiftUI renderer fetches through `AsyncImage` after `BasicCatalog.sanitizeMediaURL`, both of which accept any `http:`/`https:`/`data:` origin. The browser and URLSession fetch remote hosts by default. Windows is the only target with a host-identity policy, and that policy ships empty.

## Design

A per-app media policy declared in the manifest, compiled into the Windows host, with an opt-in runtime escape hatch. All sources of allowlist entries are app-authored; the difference is auditability. A static list is reviewable at build time and pinned. Allow-all-HTTPS mirrors what the Web and Apple targets accept by default, but stays an explicit manifest decision. A runtime-disclosed list is discovered only by reading app behavior, which is why the escape hatch is opt-in per app.

### Manifest

Add an optional `media` block to `tertium.json`. All fields are optional, and the block is parsed by the typed `Manifest` struct in `crates/tertium-compiler/src/project.rs` under the existing `deny_unknown_fields` rule.

```json
{
  "name": "weather",
  "targets": ["web", "ios", "macos", "windows"],
  "media": {
    "hosts": ["api.weather.gov"],
    "runtimeDisclosure": true
  }
}
```

`hosts` is the compile-time allowlist of exact host names. `allowAnyHttps` opts the app into the renderer's `MediaPolicy.AnyPublicHttps` and defaults to false. `runtimeDisclosure` opts the app into runtime-disclosed hosts and defaults to false. With no `media` block, the allowlist is empty, disclosure is off, and any-HTTPS is off: fail-closed, which preserves today's secure behavior for apps that declare nothing.

`hosts` and `allowAnyHttps` are mutually exclusive — the renderer's resolver constructor throws when a policy carries both, so the compiler rejects the mix at build time instead. `runtimeDisclosure` with `allowAnyHttps` is also rejected: it can only add hosts to a policy that already allows everything.

The compiler validates every `hosts` entry at build time: a bare host name or IP address, with no scheme, port, path, userinfo or wildcard. The rules mirror the resolver's construction checks so a bad manifest fails the build instead of throwing when the host starts. This matches the project preference for compiler errors over runtime errors.

### Compiler

`crates/tertium-compiler/src/generate/windows.rs` emits a small `GeneratedMedia.cs` beside `GeneratedControls.cs`, carrying three constants: the static host list, the any-HTTPS flag, and the runtime-disclosure flag. The shell files copied verbatim into `.tertium/hosts/windows` stay verbatim; the per-app values travel in generated files, exactly as the control registry already does.

### Host shell

`hosts/windows/Host/MainWindow.xaml.cs` changes once and propagates to every generated Windows host through the verbatim copy in the generator:

- Build one `MediaResolver` owned by the host from `GeneratedMedia`: `MediaPolicy.AnyPublicHttps` when the any-HTTPS flag is true, otherwise `AllowedHosts` from the static list. Create the router with `A2UIRouter.CreateWithResolver`, and dispose the resolver after the router, as the renderer requires for a caller-owned resolver.
- When `GeneratedMedia.RuntimeDisclosure` is true, read `mediaHosts` from each incoming batch and call the resolver's `AllowHost` for each disclosed host before `router.Push`, so a disclosure lands ahead of the images it authorizes.
- When the flag is false, `mediaHosts` in a batch is ignored.

The renderer checkout is not modified, except as described in [Renderer](#renderer). The allowlist stays a host-side policy, as the renderer's documentation intends.

### Renderer

One renderer change proved unavoidable: the media HTTP client has to identify itself. The NWS API — the Weather sample's icon host — rejects UA-less requests with 403, and the resolver's `HttpClient` sent none, so even a correctly allowlisted host could not serve icons on Windows. `MediaResolver` now sends a default `User-Agent` identifying the renderer. That is HTTP identity, not policy: the allowlist still decides which hosts are reachable, and the policy's risks are unchanged.

### Session

`crates/tertium-session/src/page.rs` gains a `mediaHosts` field on `Batch`, flushed into outgoing batches alongside `messages` and the existing disclosures (`themeMode`, `languageTag`, `drawerLabels`). App controllers supply hosts through a typed session API rather than the session guessing: the controller already sees the media URLs it fetched from the network, so disclosure happens where the app learns its hosts. The session never scans arbitrary model strings for URLs; that would disclose hosts from unrelated text and widen the policy by accident.

### Trust model

Both the static list and the disclosed list come from the app's own code, so runtime disclosure crosses no new trust boundary; the security delta is auditability, not authorization. `allowAnyHttps` is a different statement: the app author accepts the renderer's documented risks for any HTTPS host — tracking and data disclosed in URLs, and private-network reach for audio and video hosts. It stays available because the Web and Apple targets accept every origin by default, and a Windows app that mirrors them should be able to say so explicitly in the manifest instead of working around the policy. DNS pinning, the public-address check for images, the redirect refusal and the byte limits still apply. Web and Apple hosts ignore `mediaHosts` because they carry no allowlist; one session behavior serves all targets.

## Non-goals

- No change to the renderer checkout in `openclaw-windows-node` beyond the default media `User-Agent`; the allowlist, its validation and its diagnostics all stay as shipped.
- No session-side proxying of media or inlining of icons as `data:` URLs. That would fix every platform at once but changes the data flow and fattens the icon cache.
- No per-app code for the common case. An app with a fixed set of media hosts writes one manifest line.

## Alternatives considered

- **Runtime disclosure by default.** Zero per-app configuration, but the policy becomes reactive and un-auditable for every app, including those that never wanted it. Rejected as the default; retained as the opt-in escape hatch.
- **Wildcards in `hosts`.** The renderer forbids wildcards in `AllowedHosts`, and inventing pattern syntax in the manifest would diverge from the policy it compiles to. `allowAnyHttps` expresses the all-hosts case directly. Rejected.
- **Hardcoding hosts in the verbatim shell.** Fixes the Weather sample but is wrong for every other app. Rejected.
- **Session-side `data:` inlining.** Platform-independent, but it rewrites the data flow to work around one renderer's policy and bloats the cache with base64 bytes. Rejected.

## Implementation order

1. Default `User-Agent` on the renderer's media HTTP client in `a2ui-winui` (`MediaResolver`), so allowlisted hosts that reject UA-less requests can serve images.
2. Manifest field plus compile-time validation in `crates/tertium-compiler/src/project.rs`.
3. `GeneratedMedia.cs` emission in `crates/tertium-compiler/src/generate/windows.rs`.
4. Shell wiring in `hosts/windows/Host/MainWindow.xaml.cs` (caller-owned resolver, policy from generated constants, conditional `mediaHosts`).
5. `Batch.mediaHosts` and the disclosure API in `crates/tertium-session`.
6. Weather manifest declares `media.hosts: ["api.weather.gov"]` with disclosure off; verify icons on Windows.