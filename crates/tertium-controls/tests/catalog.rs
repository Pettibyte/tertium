//! Check compatibility with the pre-migration catalog without using it at build time.

use tertium::{PageModel, Value, json};
use tertium_controls::{Grid, catalog};

#[test]
fn generated_schema_preserves_the_original_wire_contract() {
    // The named action is now reusable. Inline it for this structural comparison only.
    let mut wire = catalog()["catalog"].take();
    // The historical fixture predates Sheet. Check its new contract separately.
    let sheet = wire["components"]
        .as_object_mut()
        .unwrap()
        .remove("Sheet")
        .unwrap();
    assert_eq!(
        sheet["required"],
        json!([
            "component",
            "open",
            "dismissible",
            "title",
            "dismiss",
            "child"
        ])
    );
    assert_eq!(
        sheet["properties"]["dismiss"]["$ref"],
        "#/$defs/NamedAction"
    );
    assert_eq!(
        wire["$defs"]["anyComponent"]["oneOf"]
            .as_array_mut()
            .unwrap()
            .pop(),
        Some(json!({"$ref":"#/components/Sheet"}))
    );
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
    assert_eq!(controls.as_object().unwrap().len(), 3);
    assert_eq!(controls["Sheet"]["events"], json!({"dismiss":{}}));
    assert_eq!(controls["VisibilityContainer"]["bindings"], json!({}));
}
