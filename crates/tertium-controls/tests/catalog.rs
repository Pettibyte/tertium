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

#[test]
fn every_control_points_at_a_windows_adapter() {
    // The renderer supplies Basic. The control package ships its own native builders.
    let controls = &catalog()["components"];
    for name in ["VisibilityContainer", "DataGrid", "Sheet"] {
        let pointer = controls[name]["implementations"]["windows"]
            .as_str()
            .unwrap_or_else(|| panic!("{name} has no Windows implementation"));
        assert_eq!(pointer, format!("windows/{name}.cs"));
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(pointer)
                .is_file()
        );
    }
}
