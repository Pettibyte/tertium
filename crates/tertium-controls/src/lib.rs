//! Declare portable controls and export one catalog per package. Renderer code stays outside Rust.

extern crate self as tertium_controls;

mod contract;
mod models;

pub use contract::*;
pub use models::*;
pub use tertium_control_macros::Control;

#[allow(dead_code)]
#[derive(Control)]
#[control(
    web = "../../hosts/web/src/react/visibility.tsx",
    ios = "TertiumControls.swift",
    macos = "TertiumControls.swift",
    windows = "../../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/VisibilityContainer.cs"
)]
struct VisibilityContainer {
    visible: Dynamic<bool>,
    child: ComponentId,
}

#[allow(dead_code)]
#[derive(Control)]
#[control(
    web = "../../hosts/web/src/react/data-grid.tsx",
    ios = "TertiumControls.swift",
    macos = "TertiumControls.swift",
    windows = "../../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/DataGrid.cs"
)]
struct DataGrid {
    data: Binding<Grid>,
    actions: Vec<NamedAction<RowEvent>>,
}

/// User dismissal requests have no payload. The controller owns the open flag.
#[derive(tertium::PageModel)]
pub struct SheetDismiss {}

#[allow(dead_code)]
#[derive(Control)]
#[control(
    web = "../../hosts/web/src/react/sheet.tsx",
    ios = "TertiumControls.swift",
    macos = "TertiumControls.swift",
    windows = "../../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/Sheet.cs"
)]
struct Sheet {
    open: Dynamic<bool>,
    dismissible: Dynamic<bool>,
    title: Dynamic<String>,
    dismiss: NamedAction<SheetDismiss>,
    child: ComponentId,
}

catalog!(
    "https://tertium.dev/catalogs/tertium/v1/catalog.json",
    [VisibilityContainer, DataGrid, Sheet]
);
