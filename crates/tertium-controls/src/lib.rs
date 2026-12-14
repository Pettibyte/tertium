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
    ios = "TertiumControls.swift"
)]
struct VisibilityContainer {
    visible: Dynamic<bool>,
    child: ComponentId,
}

#[allow(dead_code)]
#[derive(Control)]
#[control(
    web = "../../hosts/web/src/react/data-grid.tsx",
    ios = "TertiumControls.swift"
)]
struct DataGrid {
    data: Binding<Grid>,
    actions: Vec<NamedAction<RowEvent>>,
}

catalog!(
    "https://tertium.dev/catalogs/tertium/v1/catalog.json",
    [VisibilityContainer, DataGrid]
);
