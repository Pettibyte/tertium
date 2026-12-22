# Windows renderer probe

The probe runs shared fixtures in a real WinUI window on an interactive Windows x64 desktop. It simulates session responses. The separate app in `session` runs the Rust session. See the [Windows target plan](../../specs/windows-target-v2.md).

## Expected layout

Use the [tested revisions](../../specs/windows-status.md#v2-host-owned-catalogs) of `a2ui-winui` and `json-everything` beside `tertium-ui`. For a different schema library location, set `JsonEverythingRoot` to its absolute path before building. The probe references the renderer project directly.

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

Build the session with the current compiler first. Rebuild the probe after any change to a package. The probe compiles the same generated registry and C# sources as the session host. From `samples/windows-probe`, run:

```powershell
Push-Location session
try { ttm build windows } finally { Pop-Location }
dotnet build -c Release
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