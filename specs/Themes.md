# Themes

Status: open. This document tracks theme work across renderers. The first item is a spacing divergence between the Web and WinUI renderers. Theme work is scheduled for later; the item is recorded here so it is not lost.

## Item 1: renderers disagree on spacing

The Web and WinUI renderers draw the same Basic catalog JSON with different spacing defaults, so one app looks different on each target. The A2UI 1.0 wire carries no theme or spacing payload. Neither renderer can be told the app's spacing, so each ships its own defaults, and the defaults disagree.

What we see on the Weather sample. On Web, cards float in a gutter and stacked cards separate widely. On WinUI, cards sit flush, list rows get only a small gap, and content is inset only by each card's own padding. The card shadow that marks depth on Web is absent on WinUI.

Where the defaults live. The table lists the current defaults for the components the Weather sample uses.

| Component | Web (`@a2ui/web_core`) | WinUI (`A2UI.WinUI`) |
| --- | --- | --- |
| Card | 16px padding, 16px outer margin, 1px border, shadow | 16px padding, 1px border; no margin, no shadow |
| Column, Row | 16px gap between children | no spacing; the adapter contract assigns spacing to item margins |
| List | 24px inline padding | fixed 6px spacing |
| Button | CSS padding | native Fluent padding |
| Outer gutter | page CSS | window `Padding="16"` in the host shell |

Source locations. Web: `src/universal/basic_catalog/components/Card.js`, `Column.js`, `Row.js`, and `List.js` in the `@a2ui/web_core` package. WinUI: `src/Rendering/Renderers/Card.cs`, `Column.cs`, `Row.cs`, and `List.cs` in the renderer checkout. The 0.8 WinUI `CardRenderer` honors a theme spacing value, but the 1.0 `Card` factory passes none, and the 1.0 wire has no theme payload to pass.

Why it is not fixed yet. There is no spacing knob on the wire, so aligning the targets means choosing a reference renderer or extending the protocol. Both are design decisions that belong with the broader theme work. The WinUI adapters also document their no-spacing contract ("spacing is assigned to item margins, never to internal padding or gaps"), so changing them reverses a documented decision.

Directions to consider when theme work begins:

1. WinUI adopts Web's outer spacing. Cards get an outer margin and containers get a gap. This reverses the adapters' documented contract.
2. Web drops its outer spacing and matches WinUI's tighter native look. This makes every Web app denser and loses the card gutter.
3. The protocol carries a theme or spacing payload, so an app can declare spacing per surface and both renderers read it. This is the only direction that lets apps choose, and it is the natural home for the rest of the theme work.

Scope note. The table is the starting inventory, not the full audit. Button, TextField, dividers, and the other Basic components need the same comparison when theme work begins.
## Item 2: Windows light/dark switching is host-side and half-live

Status: fixed for launch, restart, and the visible page; one renderer-side limit remains (captured card colors).

What was wrong. The Windows host applied the session theme with `Root.RequestedTheme`, a subtree scope. The window paints its client area from the application scope, which the subtree switch never touched, so light mode showed light controls on a black page. Restarting did not help because the same subtree switch ran at launch.

What the host does now (`hosts/windows/Host/MainWindow.xaml.cs`, `ApplyTheme`). One path, at launch and mid-session alike:

- Switch `Root.RequestedTheme` (subtree scope) so every control in the session resolves the chosen theme.
- Paint `Root.Background`, the scroll view that covers the whole client area, with an opaque brush mirroring the theme dictionary page colors (white light, black dark). The window itself paints its client area from the application theme and has no Background of its own.
- System mode overrides nothing: the platform default already follows the platform, and the mirror is cleared so the window paint — the platform theme — shows through. No platform-preference lookup is needed, so the host never touches the registry.

Why the host never switches at application scope. On this WinUI build (Microsoft.WindowsAppSDK 2.7.0) any change to `Application.Current.RequestedTheme` after the theme dictionaries merge crashes inside `CoreMessagingXP.dll` with stowed exception `0xC000027B`: at launch with a saved choice, mid-session on a toggle, and on a deferred dispatcher tick alike. Moving the session startup before the merge (App constructor) to read the saved choice early crashes too, so the choice can only travel by the subtree-and-mirror path. The startup batch, session creation, and surface mount all stay inside the window constructor, after `InitializeComponent`.

Remaining limit, theme work:

1. Renderer views capture theme brushes at creation (`Card.CreateBorder` reads `Application.Current.Resources`), and the application scope never changes, so captured colors — card fills among them — always follow the platform theme regardless of the session override. Only subtree-resolved colors and the opaque mirror follow the session. Making renderer views theme-reactive (resource references instead of captured instances) would let the session override reach captured colors too, and would be the prerequisite for revisiting an application-scope switch once the WinUI fault is understood or fixed.
2. The opaque `Root.Background` mirror hardcodes the two page colors the theme dictionaries use. If theme work introduces app-chosen page colors, the mirror must read them instead.

Verification. `samples/weather/theme-verify.ps1` launches with a fresh store, samples the background, toggles twice through the navigation drawer (None to Dark to Light, because the first toggle from unset lands on the platform preference), and restarts with the same store to check the saved choice renders at launch. It needs an unlocked desktop and prints `THEME=PASS`. Screenshots land in `samples/windows-screenshots/` as `theme-1-launch.png`, `theme-2-toggled.png`, `theme-3-restart.png`.
