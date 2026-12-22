//! Exercise the pinned A2UI schemas and Web contract checks together.

use serde_json::{Value, json};
use std::{fs, path::Path};
use tertium_compiler::{
    Project, action_sources, check_project_screen, check_screen, discover, register_catalogs,
};

const BASIC: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
const TERTIUM: &str = "https://tertium.dev/catalogs/tertium/v1/catalog.json";
const PATH: &str = "app/test.t.json";
const COMPONENTS: &str = "/createSurface/components";

#[test]
fn generated_host_fixture_covers_the_pinned_catalog() {
    // A catalog upgrade must not silently add untested components or functions.
    use std::collections::BTreeSet;
    fn collect(value: &Value, key: &str, names: &mut BTreeSet<String>) {
        // Calls can appear inside other calls, checks, and action contexts.
        match value {
            Value::Object(fields) => {
                if let Some(name) = value[key].as_str() {
                    names.insert(name.to_owned());
                }
                for child in fields.values() {
                    collect(child, key, names);
                }
            }
            Value::Array(items) => {
                for item in items {
                    collect(item, key, names);
                }
            }
            _ => {}
        }
    }
    let catalog: Value = serde_json::from_str(include_str!(
        "../a2ui/catalogs/basic/v1/catalog.json"
    ))
    .unwrap();
    for (key, section) in [("component", "components"), ("@call", "functions")] {
        let mut names = BTreeSet::new();
        for screen in [
            include_str!("../../../tests/basic-catalog/fixture/index.t.json"),
            include_str!("../../../tests/basic-catalog/fixture/catalog.t.json"),
        ] {
            collect(&serde_json::from_str(screen).unwrap(), key, &mut names);
        }
        assert_eq!(
            names,
            catalog[section]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect()
        );
    }
}

fn surface(components: Value) -> Value {
    json!({"version":"1.0", "createSurface":{"surfaceId":"test", "catalogId":BASIC, "components":components}})
}

fn contract() -> Value {
    json!({"model":{"name":"string", "enabled":"boolean", "rows":[{"title":"string", "notes":[{"text":"string"}]}], "a/b~":"string", "count":"integer"}, "actions":{"save":{"name":"string"}, "details":{"data":{"names":["string"],"count":"integer"}}}})
}

fn pass(ui: &Value) {
    check_screen(Path::new(PATH), ui, &contract()).unwrap();
}

fn fail(ui: &Value, text: &[&str]) {
    let error = check_screen(Path::new(PATH), ui, &contract()).unwrap_err();
    assert!(error.starts_with(PATH), "{error}");
    for needle in text {
        assert!(error.contains(needle), "expected {needle:?} in {error:?}");
    }
}

#[test]
fn typed_catalog_functions() {
    // A lazy validator used to panic on /functions/required even for formatNumber.
    let mut ui = surface(json!([{"id":"root","component":"Text","text":{
        "@call":"formatNumber","args":{"value":{"@path":"/count"}}
    }}]));
    pass(&ui);
    let text = "/createSurface/components/0/text";
    ui.pointer_mut(text).unwrap()["args"]["value"] = json!({"@path":"/name"});
    fail(&ui, &["/name", "number", "string"]);
    *ui.pointer_mut(text).unwrap() = json!({"@call":"not","args":{"value":false}});
    fail(&ui, &["boolean", "string"]);
    *ui.pointer_mut(text).unwrap() = json!({"@call":"formatCurrency","args":{"value":1}});
    fail(&ui, &["A2UI schema"]);
}

#[test]
fn all_catalog_functions_check_nested_bindings_and_return_types() {
    // Validation results and boolean expressions are both legal check conditions.
    let mut ui = surface(
        json!([{"id":"root","component":"TextField","label":"Name","value":{"@path":"/name"},"@checks":[
            {"condition":{"@call":"required","args":{"value":{"@path":"/name"}}}},
            {"condition":{"@call":"regex","args":{"value":{"@path":"/name"},"pattern":"[a-z]"}}},
            {"condition":{"@call":"email","args":{"value":{"@path":"/name"}}}},
            {"condition":{"@call":"length","args":{"value":{"@path":"/name"},"min":1}}},
            {"condition":{"@call":"numeric","args":{"value":{"@path":"/count"},"min":0}}},
            {"condition":{"@call":"and","args":{"values":[{"@call":"not","args":{"value":false}},{"@call":"or","args":{"values":[false,{"@path":"/enabled"}]}}]}}}
        ]}]),
    );
    pass(&ui);
    ui.pointer_mut("/createSurface/components/0/@checks/5/condition/args/values/1/args/values/1")
        .unwrap()["@path"] = json!("/count");
    fail(&ui, &["boolean", "/count"]);
    ui.pointer_mut("/createSurface/components/0/@checks/0/condition/args/value")
        .unwrap()["@path"] = json!("/unknown");
    fail(&ui, &["/unknown"]);
    for call in [
        json!({"@call":"formatString","args":{"value":{"@path":"/name"}}}),
        json!({"@call":"formatCurrency","args":{"value":{"@path":"/count"},"currency":"USD"}}),
        json!({"@call":"formatDate","args":{"value":{"@path":"/name"},"format":"yyyy-MM-dd"}}),
        json!({"@call":"pluralize","args":{"value":{"@path":"/count"},"one":"row","other":"rows"}}),
    ] {
        pass(&surface(
            json!([{"id":"root","component":"Text","text":call}]),
        ));
    }
}

#[test]
fn function_arguments_use_the_callers_template_scope() {
    // The index is a protocol function, not a Basic Catalog extension.
    let index = json!({"@call":"@index","args":{"offset":1}});
    let number = json!({"@call":"formatNumber","args":{"value":index}});
    fail(
        &surface(json!([{"id":"root","component":"Text","text":number}])),
        &["@index", "template"],
    );
    let mut ui = surface(json!([
        {"id":"root","component":"List","children":{"componentId":"row","path":"/rows"}},
        {"id":"row","component":"Text","text":number}
    ]));
    pass(&ui);
    let text = "/createSurface/components/1/text";
    *ui.pointer_mut(text).unwrap() =
        json!({"@call":"formatString","catalogId":BASIC,"args":{"value":{"@path":"title"}}});
    pass(&ui);
    ui.pointer_mut(text).unwrap()["args"]["value"]["@path"] = json!("name");
    fail(&ui, &["name"]);
    ui.pointer_mut(text).unwrap()["catalogId"] = json!(TERTIUM);
    fail(&ui, &["catalog"]);
}

#[test]
fn renderer_actions_do_not_register_rust_handlers() {
    // Opening an external link must be an action, not an expression in a text label.
    let mut ui = surface(json!([
        {"id":"root","component":"Button","child":"title","action":{"functionCall":{"@call":"openUrl","args":{"url":"https://example.com/"}}}},
        {"id":"title","component":"Text","text":"Site"}
    ]));
    pass(&ui);
    let dir = project_dir(&json!({"name":"Test","targets":["web"]}));
    let project = discover(dir.path()).unwrap();
    assert!(
        action_sources(&project, Path::new(PATH), &ui)
            .unwrap()
            .is_empty()
    );
    ui.pointer_mut("/createSurface/components/0/action/functionCall/args")
        .unwrap()["url"] = json!({"@path":"/count"});
    fail(&ui, &["/count", "string"]);
    *ui.pointer_mut("/createSurface/components/0/action/functionCall")
        .unwrap() = json!({"@call":"formatNumber","args":{"value":42}});
    fail(&ui, &["void", "string"]);
}

#[test]
fn checks_a_form_and_bound_action() {
    let mut ui = surface(json!([
        {"id":"root", "component":"Column", "children":["name", "save", "status"]},
        {"id":"name", "component":"TextField", "label":"Name", "value":{"@path":"/name"}},
        {"id":"save", "component":"Button", "child":"save_label", "action":{"event":{"name":"save", "context":{"name":{"@path":"/name"}}}}},
        {"id":"save_label", "component":"Text", "text":"Save"},
        {"id":"status", "component":"Text", "text":{"@path":"/a~1b~0"}, "@accessibility":{"live":"polite", "hidden":{"@path":"/enabled"}}}
    ]));
    pass(&ui);
    ui["createSurface"]["components"][2]["action"]["event"]["context"]["name"] =
        json!({"@path":"/enabled"});
    fail(
        &ui,
        &[
            "component \"save\"",
            "action \"save\"",
            "/enabled",
            "string",
            "boolean",
        ],
    );
}

#[test]
fn uses_catalog_and_message_schema_constraints() {
    let mut ui = surface(json!([{ "id":"root", "component":"Text", "text":"Hello" }]));
    pass(&ui);
    ui["version"] = json!("0.9");
    fail(&ui, &["A2UI schema", "/version"]);
    ui["version"] = json!("1.0");
    ui.pointer_mut(COMPONENTS).unwrap()[0]["variant"] = json!("nonexistent");
    fail(&ui, &["A2UI schema", "root", "variant"]);
    ui.pointer_mut(COMPONENTS).unwrap()[0]
        .as_object_mut()
        .unwrap()
        .remove("variant");
    ui.pointer_mut(COMPONENTS).unwrap()[0]["typo"] = json!(true);
    fail(&ui, &["A2UI schema", "root", "typo"]);
    ui.pointer_mut(COMPONENTS).unwrap()[0]
        .as_object_mut()
        .unwrap()
        .remove("text");
    fail(&ui, &["A2UI schema", "root", "text"]);
}

#[test]
fn distinguishes_schema_and_web_support() {
    // Catalog membership permits Video, but its schema still requires a URL.
    pass(&surface(
        json!([{ "id":"root", "component":"Video", "url":"https://example.test/video.mp4" }]),
    ));
    fail(
        &surface(json!([{ "id":"root", "component":"Video" }])),
        &["A2UI schema", "url"],
    );
    fail(
        &surface(
            json!([{ "id":"root", "component":"Text", "@catalogId":"https://example.test/catalog.json", "text":"Hello" }]),
        ),
        &["root", "unknown catalog", "target web"],
    );
}

#[test]
fn unknown_catalog_names_the_selected_target() {
    // No renderer is loaded during a native-only screen check.
    let dir = project_dir(
        &json!({"name":"Test", "targets":["ios"], "ios":{"bundleId":"org.tertium.test"}}),
    );
    let project = discover(dir.path()).unwrap();
    let ui = surface(
        json!([{"id":"root","component":"Text","@catalogId":"https://example.test/unknown.json","text":"Hello"}]),
    );
    let error = check_project_screen(&project, Path::new(PATH), &ui, &contract()).unwrap_err();
    assert!(
        error.contains("target ios") && !error.contains("target web"),
        "{error}"
    );
}

fn controls_project(dir: &tempfile::TempDir) -> Project {
    // Run the rejection fixtures against a project with the Tertium controls catalog registered.
    let mut project = discover(dir.path()).unwrap();
    register_catalogs(&mut project, &[tertium_controls::catalog()]).unwrap();
    project
}

#[test]
fn checks_visibility_in_a_mixed_catalog_surface() {
    let dir = project_dir(&json!({"name":"Test", "targets":["web"]}));
    let project = controls_project(&dir);
    let check = |ui: &Value| check_project_screen(&project, Path::new(PATH), ui, &contract());
    let pass = |ui: &Value| check(ui).unwrap();
    let fail = |ui: &Value, needles: &[&str]| {
        let error = check(ui).unwrap_err();
        for needle in needles {
            assert!(error.contains(needle), "{error}");
        }
    };
    let mut ui = surface(json!([
        {"id":"root", "component":"VisibilityContainer", "@catalogId":TERTIUM, "visible":{"@path":"/enabled"}, "child":"input"},
        {"id":"input", "component":"TextField", "label":"Name", "value":{"@path":"/name"}}
    ]));
    pass(&ui);
    ui["createSurface"]
        .as_object_mut()
        .unwrap()
        .remove("catalogId");
    fail(&ui, &["input", "select a catalog"]);
    ui["createSurface"]["components"][1]["@catalogId"] = json!(BASIC);
    pass(&ui);
    ui["createSurface"]["components"][0]["visible"] = json!({"@path":"/name"});
    fail(&ui, &["root", "visible", "/name", "boolean"]);
    ui["createSurface"]["components"][0]["visible"] = json!("true");
    fail(&ui, &["A2UI schema", "visible"]);
    ui["createSurface"]["components"][0]["visible"] = json!(true);
    ui["createSurface"]["components"][0]["child"] = json!("undefined");
    fail(&ui, &["root", "missing child", "undefined"]);
    ui["createSurface"]["components"][0]["@catalogId"] = json!(BASIC);
    fail(&ui, &["VisibilityContainer", "not defined in catalog"]);
}

#[test]
fn checks_nested_child_list_scopes() {
    let mut ui = surface(json!([
        {"id":"root", "component":"List", "children":{"componentId":"row", "path":"/rows"}},
        {"id":"row", "component":"Row", "children":["title", "notes"]},
        {"id":"title", "component":"Text", "text":{"@path":"title"}},
        {"id":"notes", "component":"Column", "children":{"componentId":"note", "path":"notes"}},
        {"id":"note", "component":"Row", "children":["note_text", "name"]},
        {"id":"note_text", "component":"Text", "text":{"@path":"text"}},
        {"id":"name", "component":"Text", "text":{"@path":"/name"}}
    ]));
    pass(&ui);
    ui["createSurface"]["components"][0]["children"]["path"] = json!("/name");
    fail(&ui, &["root", "ChildList", "/name", "expected a list"]);
    ui["createSurface"]["components"][0]["children"]["path"] = json!("/rows");
    ui["createSurface"]["components"][5]["text"] = json!({"@path":"title"});
    fail(&ui, &["note_text", "binding \"title\"", "no field"]);
}

#[test]
fn checks_graph_including_template_edges() {
    for (nodes, expected) in [
        (
            json!([{ "id":"other", "component":"Text", "text":"hello" }]),
            "missing root",
        ),
        (
            json!([{ "id":"root", "component":"Text", "text":"hello" }, {"id":"root", "component":"Text", "text":"again" }]),
            "duplicate component",
        ),
        (
            json!([{ "id":"root", "component":"List", "children":{"componentId":"missing", "path":"/rows"} }]),
            "missing child",
        ),
        (
            json!([{ "id":"root", "component":"List", "children":{"componentId":"row", "path":"/rows"} }, {"id":"row", "component":"Row", "children":["root"]}]),
            "cycle",
        ),
        (
            json!([{ "id":"root", "component":"Text", "text":"hello" }, {"id":"extra", "component":"Text", "text":"again" }]),
            "unreachable",
        ),
    ] {
        fail(&surface(nodes), &[expected]);
    }
}

#[test]
fn checks_recursive_action_literals_and_exact_payloads() {
    let mut ui = surface(json!([
        {"id":"root", "component":"Button", "child":"label", "action":{"event":{"name":"details", "context":{"data":{"names":[{"@path":"/name"},"literal"],"count":{"@path":"/count"}}}}}},
        {"id":"label", "component":"Text", "text":"Show details"}
    ]));
    pass(&ui);
    ui["createSurface"]["components"][0]["action"]["event"]["context"]["data"]["count"] =
        json!(2.5);
    fail(&ui, &["details", "count", "integer"]);
    ui["createSurface"]["components"][0]["action"]["event"]["context"]["data"]
        .as_object_mut()
        .unwrap()
        .remove("count");
    fail(&ui, &["details", "missing field \"count\""]);
    ui["createSurface"]["components"][0]["action"]["event"]["context"]["data"]["extra"] =
        json!(true);
    fail(&ui, &["details", "unexpected field \"extra\""]);
    ui["createSurface"]["components"][0]["action"]["event"]["name"] = json!("nonexistent");
    fail(&ui, &["unknown Rust action", "nonexistent"]);
}

#[test]
fn rust_descriptors_check_nested_literals_without_a_seed() {
    // The contract contains only descriptors. Neither JSON nor example data sets a binding type.
    let mut ui = surface(json!([
        {"id":"root", "component":"Button", "child":"label", "action":{"event":{"name":"submit","context":{"rows":[{"count":2}]}}}},
        {"id":"label", "component":"Text", "text":{"@path":"/name"}}
    ]));
    let contract =
        json!({"model":{"name":"string"}, "actions":{"submit":{"rows":[{"count":"integer"}]}}});
    let path = Path::new(PATH);
    check_screen(path, &ui, &contract).unwrap();
    ui["createSurface"]["dataModel"] = json!({});
    let error = check_screen(path, &ui, &contract).unwrap_err();
    assert!(error.contains("dataModel is not allowed"), "{error}");
    ui["createSurface"]
        .as_object_mut()
        .unwrap()
        .remove("dataModel");
    let context = "/createSurface/components/0/action/event/context";
    ui.pointer_mut(context).unwrap()["rows"][0]["count"] = json!(2.5);
    let error = check_screen(path, &ui, &contract).unwrap_err();
    for text in [
        PATH,
        "action \"submit\"",
        "field \"rows\"",
        "item 0",
        "expected \"integer\"",
    ] {
        assert!(error.contains(text), "expected {text:?} in {error:?}");
    }
    ui.pointer_mut(context).unwrap()["rows"] = json!([]);
    check_screen(path, &ui, &contract).unwrap();
    ui.pointer_mut(context).unwrap()["unexpected"] = json!(true);
    let error = check_screen(path, &ui, &contract).unwrap_err();
    assert!(error.contains("unexpected field \"unexpected\""), "{error}");
}

#[test]
fn async_context_and_load_hook_are_not_screen_arguments() {
    let mut ui = surface(json!([
        {"id":"root", "component":"Button", "child":"label", "action":{"event":{"name":"refresh", "context":{"filter":"pending"}}}},
        {"id":"label", "component":"Text", "text":"Refresh"}
    ]));
    let contract = json!({"model":{}, "actions":{"refresh":{"filter":"string"}}});
    let path = Path::new(PATH);
    check_screen(path, &ui, &contract).unwrap();
    let event = "/createSurface/components/0/action/event";
    ui.pointer_mut(event).unwrap()["context"]["ctx"] = json!({});
    let error = check_screen(path, &ui, &contract).unwrap_err();
    assert!(error.contains("unexpected field \"ctx\""), "{error}");
    ui.pointer_mut(event).unwrap()["context"] = json!({"filter": false});
    let error = check_screen(path, &ui, &contract).unwrap_err();
    assert!(
        error.contains("field \"filter\": expected \"string\""),
        "{error}"
    );
    ui.pointer_mut(event).unwrap()["name"] = json!("load");
    let error = check_screen(path, &ui, &contract).unwrap_err();
    assert!(error.contains("unknown Rust action \"load\""), "{error}");
}

#[test]
fn rejects_duplicate_action_sources() {
    let ui = surface(json!([
        {"id":"root", "component":"Row", "children":["one","two"]},
        {"id":"one", "component":"Button", "child":"label", "action":{"event":{"name":"save","context":{"name":"Name"}}}},
        {"id":"two", "component":"Button", "child":"label", "action":{"event":{"name":"save","context":{"name":"Name"}}}},
        {"id":"label", "component":"Text", "text":"Save"}
    ]));
    fail(&ui, &["duplicate action", "save", "one", "two"]);
}

fn project_dir(manifest: &Value) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("tertium.json"), manifest.to_string()).unwrap();
    fs::create_dir(dir.path().join("app")).unwrap();
    fs::write(dir.path().join("app/index.t.json"), "").unwrap();
    fs::write(dir.path().join("app/index.t.rs"), "").unwrap();
    dir
}

#[test]
fn selects_catalog_by_id_and_checks_app_bindings_and_action_context() {
    const APP: &str = "https://app.test/catalog.json";
    let manifest = json!({"name":"Test", "targets":["web"]});
    let dir = project_dir(&manifest);
    // The app-owned Button is a leaf and uses an app-defined label schema.
    // The Basic Button in the same screen still needs its referenced child.
    let catalog = json!({"$id":APP,"catalogId":APP,"protocolVersion":"1.0", "components":{
        "Button":{"type":"object", "properties":{
            "component":{"const":"Button"},
            "label":{"$ref":"#/$defs/Label"},
            "action":{"$ref":"common_types.json#/$defs/Action"},
            "note":{"$ref":"common_types.json#/$defs/DataBinding"}
        }, "required":["component","label"]}
    }, "$defs":{
        "Label":{"$ref":"common_types.json#/$defs/DynamicString"},
        "anyComponent":{"$ref":"#/components/Button"}, "anyFunction":{"not":{}}
    }});
    fs::write(dir.path().join("button.tsx"), "").unwrap();
    let mut package = json!({"root":dir.path(),"catalog":catalog,"components":{
        "Button":{"implementations":{"web":"button.tsx"}}
    }});
    let mut project = discover(dir.path()).unwrap();
    register_catalogs(&mut project, std::slice::from_ref(&package)).unwrap();
    let path = Path::new(PATH);
    let mut ui = surface(json!([
        {"id":"root", "component":"Column", "children":["custom","basic"]},
        {"id":"custom", "@catalogId":APP, "component":"Button", "label":{"@path":"/name"}, "action":{"event":{"name":"save", "context":{"name":{"@path":"/name"}}}}},
        {"id":"basic", "component":"Button", "child":"text", "action":{"event":{"name":"details", "context":{"data":{"names":[],"count":1}}}}},
        {"id":"text", "component":"Text", "text":"Details"}
    ]));
    check_project_screen(&project, path, &ui, &contract()).unwrap();
    let sources = action_sources(&project, path, &ui).unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources["save"], "custom");
    assert_eq!(sources["details"], "basic");

    for (pointer, bad, expected) in [
        (
            "/label",
            json!({"@path":"/enabled"}),
            "label: binding \"/enabled\": expected \"string\"",
        ),
        ("/label", json!(42), "A2UI schema"),
        (
            "/action/event/context/name",
            json!(false),
            "action \"save\": field \"name\"",
        ),
    ] {
        let mut malformed = ui.clone();
        *malformed
            .pointer_mut(&format!("{COMPONENTS}/1{pointer}"))
            .unwrap() = bad;
        let error = check_project_screen(&project, path, &malformed, &contract()).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    ui.pointer_mut(COMPONENTS).unwrap()[1]["note"] = json!({"@path":"/name"});
    let error = check_project_screen(&project, path, &ui, &contract()).unwrap_err();
    assert!(
        error.contains("note: binding needs a type descriptor"),
        "{error}"
    );

    let mut mixed = manifest.clone();
    mixed["targets"] = json!(["web", "ios"]);
    mixed["ios"] = json!({"bundleId":"dev.example.test"});
    fs::write(dir.path().join("tertium.json"), mixed.to_string()).unwrap();
    let mut project = discover(dir.path()).unwrap();
    register_catalogs(&mut project, std::slice::from_ref(&package)).unwrap();
    let error = check_project_screen(&project, path, &ui, &contract()).unwrap_err();
    assert!(
        error.contains("no implementation for target ios"),
        "{error}"
    );

    package["components"]["Button"]["implementations"] = json!({});
    fs::write(dir.path().join("tertium.json"), manifest.to_string()).unwrap();
    let mut project = discover(dir.path()).unwrap();
    register_catalogs(&mut project, &[package]).unwrap();
    let error = check_project_screen(&project, path, &ui, &contract()).unwrap_err();
    for expected in [PATH, "custom", "Button", "no implementation for target web"] {
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn checks_grid_shape_and_two_action_sources() {
    let dir = project_dir(&json!({"name":"Test", "targets":["web"]}));
    let project = controls_project(&dir);
    let path = Path::new(PATH);
    let mut ui = surface(json!([{
        "id":"root", "component":"DataGrid", "@catalogId":TERTIUM, "data":{"@path":"/holdings"},
        "actions":[{"name":"open", "label":"Open"}, {"name":"pin", "label":{"@path":"/pin"}}]
    }]));
    let descriptors = json!({"model":{
        "holdings":{"title":"string", "fields":[{"id":"string", "label":"string", "summary":"boolean"}], "rows":[{"id":"string", "label":"string", "cells":[{"field_id":"string", "text":"string"}]}]},
        "pin":"string"
    }, "actions":{"open":{"row_id":"string"}, "pin":{"row_id":"string"}}});
    check_project_screen(&project, path, &ui, &descriptors).unwrap();
    let sources = action_sources(&project, path, &ui).unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources["open"], "root");
    assert_eq!(sources["pin"], "root");

    // Keep a matching handler in each case: only the name length changes.
    for name in ["p", ""] {
        let mut boundary = ui.clone();
        boundary.pointer_mut(COMPONENTS).unwrap()[0]["actions"][1]["name"] = json!(name);
        let mut named = descriptors.clone();
        named["actions"][name] = named["actions"]["pin"].take();
        named["actions"].as_object_mut().unwrap().remove("pin");
        assert_eq!(
            check_project_screen(&project, path, &boundary, &named).is_ok(),
            !name.is_empty()
        );
    }

    for (pointer, bad, expected) in [
        (
            "/model/holdings/fields/0/summary",
            json!("string"),
            "data: binding \"/holdings\"",
        ),
        ("/model/pin", json!("integer"), "action \"pin\": label"),
        (
            "/actions/open/row_id",
            json!("integer"),
            "event supplies {\"row_id\":\"string\"}",
        ),
        (
            "/actions/pin",
            json!({"row_id":"string","other":"string"}),
            "event supplies {\"row_id\":\"string\"}",
        ),
    ] {
        let mut malformed = descriptors.clone();
        *malformed.pointer_mut(pointer).unwrap() = bad;
        let error = check_project_screen(&project, path, &ui, &malformed).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    ui.pointer_mut(COMPONENTS).unwrap()[0]["actions"][1]["name"] = json!("unknown");
    let error = check_project_screen(&project, path, &ui, &descriptors).unwrap_err();
    assert!(error.contains("unknown Rust action \"unknown\""), "{error}");
    ui.pointer_mut(COMPONENTS).unwrap()[0]["actions"][1]["name"] = json!("open");
    let error = action_sources(&project, path, &ui).unwrap_err();
    assert!(error.contains("duplicate action \"open\""), "{error}");
    assert_eq!(
        check_project_screen(&project, path, &ui, &descriptors).unwrap_err(),
        error
    );
}

#[test]
fn checks_app_owned_numeric_series_and_binding_wire_shape() {
    // The framework catalog alone cannot supply the app's control.
    const APP: &str = "https://app.test/catalog.json";
    let dir = project_dir(&json!({"name":"Test", "targets":["web"]}));
    let mut project = controls_project(&dir);
    let mut ui = surface(json!([{
        "id":"root", "component":"PerformancePlot", "@catalogId":APP, "points":{"@path":"/series"}
    }]));
    let mut descriptors = json!({"model":{"series":[{"x":"integer","y":"number"}]},"actions":{}});
    let path = Path::new(PATH);
    let error = check_project_screen(&project, path, &ui, &descriptors).unwrap_err();
    assert!(error.contains("unknown catalog"), "{error}");

    fs::write(dir.path().join("plot.tsx"), "").unwrap();
    let plot = tertium_controls::Definition {
        name: "PerformancePlot",
        implementations: &[("web", "plot.tsx")],
        properties: vec![(
            "points",
            tertium_controls::Role::Binding(json!([{"x":"number","y":"number"}])),
        )],
    };
    let package = tertium_controls::package(dir.path().to_str().unwrap(), APP, [plot]);
    register_catalogs(&mut project, &[tertium_controls::catalog(), package]).unwrap();
    let check_screen = |path: &Path, ui: &Value, contract: &Value| {
        check_project_screen(&project, path, ui, contract)
    };
    check_screen(path, &ui, &descriptors).unwrap();
    descriptors["model"]["series"][0]["y"] = json!("string");
    let error = check_screen(path, &ui, &descriptors).unwrap_err();
    assert!(
        error.contains(
            "points: binding \"/series\": expected [{\"x\":\"number\",\"y\":\"number\"}]"
        ),
        "{error}"
    );
    ui.pointer_mut(COMPONENTS).unwrap()[0]["points"] = json!([]);
    let error = check_screen(path, &ui, &descriptors).unwrap_err();
    assert!(
        error.contains("A2UI schema") && error.contains("points"),
        "{error}"
    );
}
