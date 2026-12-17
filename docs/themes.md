---
title: "Theme your app"
nav_order: 120
---

# Theme your app

Set a theme once for the app shell and its screens. Use the same tokens on Web, Android, iOS, and macOS. The controls keep their platform appearance. A token describes a role, not an exact visual match across platforms.

> The generated Web, iOS, and macOS hosts support session appearance changes. Other renderer integrations below are proposals.

## Define the theme

Set the `theme` property in `tertium.json` to an object like this: This file is Tertium configuration, not an A2UI message. A2UI v1.0 leaves styling to the host. Do not add a `theme` field to `createSurface`.

```json
{
  "mode": "system",
  "light": { "primary": "#2455A4", "onPrimary": "#FFFFFF" },
  "dark": { "primary": "#A9C7FF", "onPrimary": "#102544" },
  "textScale": 1.0,
  "density": "comfortable"
}
```

| Token | What it controls |
| --- | --- |
| `mode` | `system`, `light`, or `dark`. The default is `system`, which follows the platform preference. |
| `light` and `dark` | Brand colors for each appearance. A missing palette uses the host defaults. A supplied palette includes both colors as `#RRGGBB` values. |
| `primary` and `onPrimary` | The primary action color and the text or icon color shown on it. Other colors come from the host theme. |
| `textScale` | A positive multiplier for the base text size. `1.0` keeps the default. It does not replace browser zoom or system text scaling. |
| `density` | `comfortable` (default) or `compact`. This changes spacing, not minimum touch targets. |

Omit `theme` to use platform defaults. Typography and density apply to the Tertium shell and controls that expose the necessary styling hooks. A stock control with fixed fonts or spacing keeps its native defaults. Tertium does not promise that `compact` reduces the spacing inside every control.

## Change appearance at runtime

From a page action or [application initializer](app-lifecycle.md#initialize-the-app-before-routing), call `ctx.set_theme_mode(tertium::ThemeMode::Dark)`. Use `Light` to force light appearance or `System` to follow subsequent device changes. The setting applies to the whole session, including the drawer and sheets. It does not replace the page or reset drafts.

The app owns persistence. Save the `ThemeMode` value through `ctx.system().storage()` if the choice must survive a restart.

## Use theme roles in a screen

Choose the `primary` variant for the main action. For example, the [sign-in form](pages.md) sets `"variant": "primary"` on its submit button. The screen does not repeat the brand colors. Tertium supplies them through the renderer host, not through component properties. There are no per-control theme overrides in the app configuration.

## How the hosts apply tokens

| Renderer | Host integration | Limits to test |
| --- | --- | --- |
| **React, Lit, and Angular** | The A2UI Web renderers share the `@a2ui/web_core` Basic Catalog styles. The generated stylesheet sets `--a2ui-color-primary` and `--a2ui-color-on-primary` for each forced mode and for the system `prefers-color-scheme`; `--a2ui-font-size` is computed in `rem` from `textScale`; spacing reads `--a2ui-grid-base` with a `0.5rem` default. The host selects the palette with a `data-tertium-mode` attribute and the CSS `color-scheme` property. | Check that controls inherit the tokens. A component with its own size or spacing can keep its default. |
| **Android Jetpack Compose** | Wrap the Material 3 A2UI catalog host in `MaterialTheme`. Map the palette pair to the light or dark `ColorScheme`. Map text scale to Material `Typography` in `sp`. Apply density to shell spacing and to controls with spacing hooks. | Material 3 theme inheritance is not a guarantee that every widget reads every token. Confirm behavior and protocol support on the pinned AndroidX artifacts. |
| **Apple SwiftUI** | Follow the system appearance or use `.preferredColorScheme` for a forced mode. Install a host-wide `.a2uiButtonStyle` to apply both brand colors. Use Dynamic Type scaling for the shell and spacing tokens for shell layout. | The default A2UI primary button uses white text. Tint alone does not apply `onPrimary`. Stock text and layout components can set their own fonts and spacing, so an outer modifier does not restyle them all. |
| **Flutter (optional interoperability)** | Set the light and dark `ThemeData` and `ThemeMode` in the host. Map the pair to `ColorScheme.primary` and `onPrimary`, the scale to `TextTheme`, and density to shell spacing or `VisualDensity` where applicable. | Some Basic Catalog layouts set their own spacing. This mapping is not a commitment to ship Flutter as a Tertium target. |

WinUI 3 and GTK4 do not have Tertium renderer integrations yet. They need their own token mappings and tests before Tertium claims theme support. Custom controls can consume the same host tokens. See [Create a custom control](custom-controls.md).

## Check the result

1. Build the same sign-in page with a noticeable brand color on every selected target.
2. Check the primary button’s background and foreground in both light and dark modes.
3. Change the system appearance in `system` mode. Check that the host picks the correct palette without replacing the current screen data.
4. Test `compact` with large text. Check that labels fit, focus stays visible, and touch targets remain usable.

A renderer that cannot apply both brand colors to its primary action does not pass the theme check. Fix the host mapping before claiming support. Keep accessible platform defaults for controls that do not expose optional typography or spacing hooks.

## References

- [A2UI v1.0 protocol](https://a2ui.org/specification/v1.0-a2ui/)
- [A2UI Web theme tokens](https://a2ui.org/guides/client-integration/#customize-basic-catalog-theme-tokens-on-web)
- [Android Material 3 A2UI Basic Catalog](https://developer.android.com/develop/ui/compose/agentic/manage-catalogs)
- [SwiftUI A2UI button style hook](https://github.com/a2ui-project/a2ui/blob/fdf652cb8/swift/swiftui/Sources/BasicCatalog/A2UIButtonStyle.swift)
- [Flutter A2UI Basic Catalog theme wrapper](https://github.com/a2ui-project/a2ui/blob/fdf652cb8/dart/a2ui_flutter/lib/src/catalog/basic/theme.dart)
