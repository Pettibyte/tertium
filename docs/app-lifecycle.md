---
title: "App lifecycle"
nav_order: 110
---

# App lifecycle

An app can go into the background and return with its screens intact. It can also restart with no memory of the previous session. Tertium treats those cases differently.

> Lifecycle events ship on Web, iOS, and macOS. This guide states the contract the session and its hosts follow.

## What your app receives

| Situation | Tertium behavior | What your Rust code owns |
| --- | --- | --- |
| The app goes into the background. | The host sends `Backgrounded` when it observes the transition. Tertium records the state and delivers the event; it does not pause or cancel your tasks. | Stop polling or subscriptions that are only useful on screen. |
| The app returns with the same session. | The host sends `Foregrounded`. Tertium keeps the current route and in-memory draft. It does not call the page’s `load` again just because the app returned. | Check session freshness and refresh stale data as needed. Update results without replacing unsaved input. |
| The process restarts, or the browser reloads or recreates a discarded tab. | Tertium opens a new session. An incoming deep link takes priority over an app-saved route. Tertium checks access before opening the destination. | Restore only the state your app explicitly saved. Reconcile pending server operations before offering a retry. |

Suspension can pause your code without warning. A hidden browser tab is not necessarily suspended. Tertium does not promise a suspend, shutdown, or final save callback. A rotation or view recreation does not itself start a new session.

A page can also declare a `foreground` hook: a method named `foreground` that takes the action context alone. Tertium runs it as a new task each time an attached page returns to the foreground.

## Keep drafts and requests separate

Save important drafts as they change, not just as the app leaves the foreground. Use the [system storage API](system-api.md) for values that are safe to keep on the device. Restore drafts only for the correct user and record. Tertium does not restore drafts automatically.

Backgrounding alone does not invalidate a page or cancel all its requests. If the page closes, a late response cannot update a new instance of that page. See [Load and refresh a list](pages.md#5-load-and-refresh-a-list) for page-scoped updates.

An approval can reach the server even if the app stops before it receives the response. On return, check the request’s status before submitting again. A canceled local request does not roll back a server operation.

## Implementation notes for Tertium

### Normalize host signals

| Host | Input to the lifecycle adapter |
| --- | --- |
| Web | Read `document.visibilityState` at startup and observe `visibilitychange`. Treat a reload or recreation after tab discard as a new session. |
| Android | Observe the app’s foreground state with `ProcessLifecycleOwner`. Keep session ownership separate from an individual Activity or Compose view. |
| iOS | Observe SwiftUI `scenePhase` for the scene that owns the session. Map `.background` and `.active` to transitions. Do not treat `.inactive` alone as background. |
| macOS | Observe SwiftUI `scenePhase`, available on macOS 11 and later. Map `.background` and `.active` to transitions as on iOS. |

Pass initial visibility in the launch context. Send `Backgrounded` and `Foregrounded` only for changes, not as a second startup signal. Suppress duplicate host notifications. Deliver lifecycle events, actions, and effect results through the same ordered queue in the Tertium app session. Do not wait for Rust before allowing the platform to suspend the app.

### Protect session and page identity

Keep the session ID stable when the host recreates a view for the same session. Keep page instance IDs separate from route IDs. A user can open the same route twice without sharing a page instance. Tag async results with the session ID and, for page work, the page instance ID. Apply results only to the intended live session and page. Cancel obsolete work where possible and discard its late updates.

### Initialize the app before routing

Set `"initialize": true` in `tertium.json` to register `async fn initialize(ctx: tertium::StartupContext<App>)` in `src/lib.rs`. This callback runs once per session, including direct visits. Use it to load preferences and initialize shared app state before any route checks access.

```rust
// Restore the appearance without making storage a prerequisite for navigation.
async fn initialize(ctx: tertium::StartupContext<App>) {
    if let Ok(Some(mode)) = ctx.system().storage().get::<tertium::ThemeMode>("appearance").await {
        ctx.set_theme_mode(mode);
    }
}
```

Initialization delays the first page. Avoid waiting for weather data or other network requests here. A link that arrives during initialization replaces the pending destination. It does not cancel initialization.

The separate `"startup": true` callback selects a saved route only when no link supplied a destination.

On a cold start, resolve the destination in this order: an incoming deep link, an app-saved route, then the default route. Use the normal [navigation and access checks](navigation.md#check-cold-starts-and-sign-in) for every destination. Do not replay pending actions during restoration. Scheduled background jobs and guaranteed delivery of lifecycle events are out of scope for v1.

## Test on each target

1. Type an approval note, background the app, then return. Check that the note and route stay intact.
2. Recreate the view without ending the session. Check that it does not start another page load.
3. End the process or reload the browser. Check that only explicitly saved state returns.
4. Open a deep link on a cold start with a different saved route. Check that the link takes priority and access checks still run.
5. Background the app during a pending approval. Check that returning does not submit it again.
6. Leave and reopen a page before a slow result arrives. Check that the old response does not update the new page.
