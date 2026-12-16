//! Exercise schema roles independently of the names in the renderer support table.

use serde_json::{Value, json};
use std::{fs, path::Path};
use tertium_compiler::{
    Project, action_sources, check_project_screen, check_screen, discover, register_catalogs,
};

const BASIC: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const LOCAL: &str = "https://example.org/controls.json";

fn screen(catalog: &str, root: Value) -> Value {
    // Use an inherited catalog ID, not a component-level override.
    json!({"version":"1.0","createSurface":{"surfaceId":"test","catalogId":catalog,"components":[root]}})
}

#[test]
fn choice_picker_checks_nested_options_list_and_rule_bindings() {
    // The definitions live in different branches of the component's allOf.
    let ui = screen(
        BASIC,
        json!({"id":"root","component":"ChoicePicker",
        "options":[{"label":{"@path":"/name"},"value":"a"}],"value":{"@path":"/selected"},
        "@checks":[{"condition":{"@path":"/valid"}}]}),
    );
    let contract =
        json!({"model":{"name":"string","selected":["string"],"valid":"boolean"},"actions":{}});
    let check = |contract: &Value| check_screen(Path::new("picker"), &ui, contract);
    check(&contract).unwrap();
    for (field, bad, label) in [
        ("name", "integer", "options[0]: label"),
        ("selected", "string", "value"),
        ("valid", "string", "@checks[0]: condition"),
    ] {
        let mut invalid = contract.clone();
        invalid["model"][field] = json!(bad);
        let error = check(&invalid).unwrap_err();
        assert!(
            error.contains(label) && error.contains("expected"),
            "{error}"
        );
    }
}

fn fixture() -> (tempfile::TempDir, Project) {
    // Supply a dummy entry file; the compiler must never execute it.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("app")).unwrap();
    for filename in ["app/index.t.rs", "app/index.t.json", "renderer.tsx"] {
        fs::write(root.join(filename), "").unwrap();
    }
    fs::write(
        root.join("tertium.json"),
        r#"{"name":"Demo","targets":["web"]}"#,
    )
    .unwrap();
    let project = discover(root).unwrap();
    (dir, project)
}

fn package(root: &Path, name: &str) -> Value {
    // The dynamic label and the binding have different sources of type information.
    json!({"root":root,"catalog":{"$id":LOCAL,"catalogId":LOCAL,"protocolVersion":"1.0",
        "components":{name:{"type":"object","properties":{
            "component":{"const":name},"score":{"$ref":"common_types.json#/$defs/DataBinding"},
            "commands":{"type":"array","items":{"$ref":"#/$defs/NamedAction"}},
            "details":{"$ref":"#/$defs/Details"}
        }}},"$defs":{
            "anyComponent":{"$ref":format!("#/components/{name}")},"anyFunction":{"not":{}},
            "NamedAction":{"type":"object","properties":{"name":{"type":"string"},"label":{"$ref":"common_types.json#/$defs/DynamicString"}},"required":["name","label"]},
            "Details":{"type":"object","properties":{"nested":{"$ref":"#/$defs/Details"},"caption":{"oneOf":[
                {"type":"string"},{"type":"object","$ref":"common_types.json#/$defs/DynamicString"}
            ]}}}
        }},"components":{name:{"implementations":{"web":"renderer.tsx"},"bindings":{"score":"number"},"events":{"commands":{"value":"number"}}}}})
}

fn example(name: &str) -> (Value, Value) {
    // The recursive reference visits a different instance at each depth.
    let ui = screen(
        LOCAL,
        json!({"id":"root","component":name,"score":{"@path":"/score"},
        "commands":[{"name":"rated","label":{"@path":"/label"}}],"details":{"nested":{"caption":{"@path":"/caption"}}}}),
    );
    (
        ui,
        json!({"model":{"score":"number","label":"string","caption":"string"},"actions":{"rated":{"value":"number"}}}),
    )
}

#[test]
fn generated_rust_packages_keep_metadata_private_and_require_target_entries() {
    // Test two independent exports together, including renderer path resolution.
    let (dir, mut project) = fixture();
    project.targets.push("ios".into());
    // The second export is synthetic: rating-controls is a private demo crate,
    // so the test builds its own catalog with the same two-target shape.
    fs::write(dir.path().join("rating.ios.tsx"), "").unwrap();
    let mut rating = package(dir.path(), "Rating");
    rating["components"]["Rating"]["implementations"] =
        json!({"ios": "rating.ios.tsx", "web": "renderer.tsx"});
    rating["components"]["Rating"]["bindings"] = json!({"value": "number"});
    rating["components"]["Rating"]["events"] = json!({"actions": {"value": "number"}});
    // Mirror the demo's Rating surface: a numeric value binding and named actions.
    rating["catalog"]["components"]["Rating"]["properties"] = json!({
        "component": {"const": "Rating"},
        "value": {"$ref": "common_types.json#/$defs/DataBinding"},
        "actions": {"type": "array", "items": {"$ref": "#/$defs/NamedAction"}}
    });
    let mut packages = [tertium_controls::catalog(), rating];
    register_catalogs(&mut project, &packages).unwrap();
    for (package, export) in project.controls.iter().zip(&packages) {
        let wire: Value =
            serde_json::from_slice(&fs::read(&package.catalog_path).unwrap()).unwrap();
        assert_eq!(wire, export["catalog"]);
        for registration in package.components.values() {
            for target in ["ios", "web"] {
                assert!(registration.implementations[target].is_absolute());
                assert!(registration.implementations[target].is_file());
            }
        }
    }
    let ui = screen(
        &project.controls[1].catalog_id,
        json!({"id":"root","component":"Rating","value":{"@path":"/score"},"actions":[{"name":"rated","label":"Rate"}]}),
    );
    let mut contract = json!({"model":{"score":"number"},"actions":{"rated":{"value":"number"}}});
    let path = Path::new("rating");
    check_project_screen(&project, path, &ui, &contract).unwrap();
    contract["actions"]["rated"]["value"] = json!("string");
    assert!(
        check_project_screen(&project, path, &ui, &contract)
            .unwrap_err()
            .contains("event supplies")
    );
    contract["model"]["score"] = json!("string");
    assert!(
        check_project_screen(&project, path, &ui, &contract)
            .unwrap_err()
            .contains("value: binding")
    );
    packages[1]["components"]["Rating"]["implementations"]
        .as_object_mut()
        .unwrap()
        .remove("ios");
    register_catalogs(&mut project, &packages).unwrap();
    assert!(
        action_sources(&project, path, &ui)
            .unwrap_err()
            .contains("no implementation for target ios")
    );
}

#[test]
fn renaming_a_package_component_preserves_binding_and_payload_checks() {
    let (dir, mut project) = fixture();
    for name in ["Rating", "Stars"] {
        let export = package(dir.path(), name);
        register_catalogs(&mut project, &[export]).unwrap();
        let (ui, contract) = example(name);
        let check =
            |contract: &Value| check_project_screen(&project, Path::new("demo"), &ui, contract);
        check(&contract).unwrap();
        assert_eq!(
            action_sources(&project, Path::new("demo"), &ui).unwrap()["rated"],
            "root"
        );
        for (pointer, bad, expected) in [
            ("/model/score", "string", "score: binding"),
            ("/actions/rated/value", "string", "event supplies"),
            ("/model/label", "boolean", "label: binding"),
            ("/model/caption", "number", "nested: caption"),
        ] {
            let mut invalid = contract.clone();
            *invalid.pointer_mut(pointer).unwrap() = json!(bad);
            let error = check(&invalid).unwrap_err();
            for needle in [LOCAL, name, expected] {
                assert!(error.contains(needle), "{error}");
            }
        }
    }
}

#[test]
fn rejects_missing_or_ambiguous_semantics_for_used_properties() {
    let (dir, mut project) = fixture();
    let (ui, contract) = example("Stars");
    for (pointer, replacement, expected) in [
        (
            "/components/Stars/bindings",
            json!({}),
            "score: binding needs",
        ),
        (
            "/components/Stars/events",
            json!({}),
            "commands[0]: event needs",
        ),
        (
            "/catalog/components/Stars/properties/score",
            json!({"$ref":"common_types.json#/$defs/DynamicString"}),
            "score: ambiguous",
        ),
        (
            "/catalog/components/Stars/properties/score",
            json!({"anyOf":[{"$ref":"common_types.json#/$defs/DynamicString"},{"$ref":"common_types.json#/$defs/DynamicBoolean"}]}),
            "score: ambiguous",
        ),
    ] {
        let mut export = package(dir.path(), "Stars");
        *export.pointer_mut(pointer).unwrap() = replacement;
        register_catalogs(&mut project, &[export]).unwrap();
        let error = check_project_screen(&project, Path::new("demo"), &ui, &contract).unwrap_err();
        for needle in [LOCAL, "Stars", expected] {
            assert!(error.contains(needle), "{error}");
        }
    }
}
