# Windows renderer probe

`WindowsProbe` sends the shared wire fixtures in `tests/session/fixtures/` to
the pinned A2UI WinUI 3 renderer. It does not use the Rust session and it does
not ship in generated apps. It is the first milestone of the
[Windows target plan](../../specs/windows-target.md): if the renderer
misbehaves on Windows, that is a renderer decision, not a host problem.

The probe mirrors `samples/macos-probe` but has no headless mode: WinUI needs
an interactive desktop session. A locked or absent desktop is an infrastructure
error, not a skip.

## Expected layout

The build couples to a sibling OpenClaw checkout:

```text
workspaces/
  tertium-ui/            this checkout, branch winui3
  openclaw-windows-node/ renderer checkout, branch a2ui-1.0
```

The project reference points at
`../../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/A2UI.WinUI.csproj`.
A missing or moved checkout fails the build with a clear MSBuild error. Record
the renderer checkout commit in
[specs/windows-status.md](../../specs/windows-status.md).

## Run the probe

From this directory (the `global.json` pins the .NET SDK the same way as the
renderer):

```powershell
dotnet build -c Release
dotnet run -c Release --no-build
```

The window shows the fixture form. Check:

- The Basic Catalog controls render: a labeled `TextField`, a `Button` whose
  child is a `Text`, and a status `Text`.
- Typing updates the bound value in the same control without losing focus.
- Selecting **Check code** emits an action whose envelope matches
  `action.json` apart from the timestamp. The probe compares and reports
  PASS or FAIL in the window, then applies `validation-update.json`.
- `/status` writes to the same surface and the same field instance: the
  status text changes in place.

Capture the window for the status record in
[specs/windows-status.md](../../specs/windows-status.md). Screen-reader focus
behavior is a manual check; record it as open if not exercised.

## Run the Tertium scenario

Phase 4 verification mounts a second surface that uses the Tertium catalog
controls (`VisibilityContainer`, `DataGrid`, `Sheet`) through the production
registration seam. Set the scenario before launching:

```powershell
$env:WINDOWS_PROBE_SCENARIO = "tertium"
dotnet run -c Release --no-build
```

The scenario pushes `tests/session/fixtures/tertium-surface.json` and plays the
session role: each action envelope becomes the model update a real session would
answer with. Three checks run in-window and assemble into one verdict:

- Visibility: focus on the inner button, hide the container, and focus must
  leave the hidden subtree.
- Grid: the two rows' action buttons must dispatch distinct `{"row_id":...}`
  payloads.
- Sheet: opening, dismissing, and closing must return focus to the pre-open
  element.

`samples/windows-probe/verify-tertium.ps1` drives the window through UI
Automation (no typing, so it also runs while the workstation is locked) and
captures the screenshots for the status record.

The probe and its results do not ship in generated apps.