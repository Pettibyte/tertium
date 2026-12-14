//! Check compatibility with the pre-migration catalog without using it at build time.

use tertium::{PageModel, Value, json};
use tertium_controls::{Grid, catalog};

#[test]
fn generated_schema_preserves_the_original_wire_contract() {
    // The named action is now reusable. Inline it for this structural comparison only.
    let mut wire = catalog()["catalog"].take();
    let items = &wire["components"]["DataGrid"]["properties"]["actions"]["items"];
    assert_eq!(items, &json!({"$ref": "#/$defs/NamedAction"}));
    let action = wire["$defs"]
        .as_object_mut()
        .unwrap()
        .remove("NamedAction")
        .unwrap();
    wire["components"]["DataGrid"]["properties"]["actions"]["items"] = action;
    let fixture: Value =
        serde_json::from_str(include_str!("../../../catalogs/tertium/v1/catalog.json")).unwrap();
    assert_eq!(wire, fixture);
}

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
    assert_eq!(controls.as_object().unwrap().len(), 2);
    assert_eq!(controls["VisibilityContainer"]["bindings"], json!({}));
}
