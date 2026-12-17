//! Check the generated catalog metadata and the private type descriptors.

use tertium::{PageModel, json};
use tertium_controls::{Grid, catalog};

#[test]
fn private_types_come_from_page_models() {
    // Only properties with extra semantics need private descriptors.
    let controls = &catalog()["components"];
    assert_eq!(
        controls["DataGrid"]["bindings"],
        json!({"data":Grid::descriptor()})
    );
    assert_eq!(
        controls["DataGrid"]["events"],
        json!({"actions":{"row_id":"string"}})
    );
    assert_eq!(controls.as_object().unwrap().len(), 3);
    assert_eq!(controls["Sheet"]["events"], json!({"dismiss":{}}));
    assert_eq!(controls["VisibilityContainer"]["bindings"], json!({}));
}