//! Session-level Home tests against the generated app with a fake host storage.
//!
//! Run `ttm check` before `cargo test`: the tests open the compiled session the
//! CLI generated, so the checked registry must exist.

use crate::test_harness::{FakeHost, Harness};
use serde_json::{json, Value};
use std::sync::Arc;

/// The five seeded city titles in order.
const SEEDED: [&str; 5] = [
    "Seattle · 47.6062, -122.3321",
    "Los Angeles · 34.0522, -118.2437",
    "Chicago · 41.8781, -87.6298",
    "New York · 40.7128, -74.006",
    "Miami · 25.7617, -80.1918",
];

/// Row titles currently on the page.
fn titles(model: &Value) -> Vec<String> {
    model["locations"]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .map(|row| row["title"].as_str().unwrap().to_owned())
        .collect()
}

/// One Home action with the source component the screen registers.
fn home(harness: &mut Harness, name: &str, source: &str, context: Value) -> Value {
    harness.action("home", name, source, context)
}

/// The Add button always supplies the three live drafts.
const DRAFTS: fn() -> Value = || json!({"label": "", "latitude": "", "longitude": ""});

#[test]
fn first_launch_seeds_the_five_cities_in_order() {
    let harness = Harness::new(Some("/"));
    assert_eq!(harness.model["show_failed"], json!(false));
    assert_eq!(titles(&harness.model), SEEDED);
    // The seed is persisted without a network request.
    let stored: Vec<Value> =
        serde_json::from_str(&harness.host.stored("weather.locations.v1").unwrap()).unwrap();
    assert_eq!(stored.len(), 5);
    assert_eq!(stored[0]["label"], json!("Seattle"));
}

#[test]
fn deleting_every_city_writes_an_empty_list_and_never_restores() {
    let mut harness = Harness::new(Some("/"));
    for id in [
        "476062_-1223321",
        "340522_-1182437",
        "418781_-876298",
        "407128_-740060",
        "257617_-801918",
    ] {
        home(&mut harness, "delete_location", "delete_button", json!({"id": id}));
    }
    // The last delete leaves an empty list on the page and in storage.
    assert_eq!(harness.model["show_empty"], json!(true));
    assert_eq!(harness.model["locations"], json!([]));
    assert_eq!(harness.host.stored("weather.locations.v1").as_deref(), Some("[]"));
    // A restart with the same storage does not restore deleted cities.
    let restarted = Harness::with_host(Some("/"), harness.host);
    assert_eq!(restarted.model["show_empty"], json!(true));
}

#[test]
fn failed_read_blocks_mutations_until_retry_succeeds() {
    // Storage that fails reads leaves Home in the failed state.
    let mut broken = Harness::with_failing_reads(Some("/"));
    assert_eq!(broken.model["show_failed"], json!(true));
    assert_eq!(broken.model["locations"], json!([]));
    // Mutations are blocked while initialization failed.
    home(&mut broken, "open_sheet", "add_button", DRAFTS());
    assert_eq!(broken.model["sheet_open"], json!(false));
    home(&mut broken, "save_location", "save_button", json!({
        "label": "", "latitude": "10", "longitude": "20"
    }));
    assert_eq!(broken.model["sheet_open"], json!(false));
    // Retry with broken storage keeps the failed state.
    home(&mut broken, "retry_init", "retry_button", json!({}));
    assert_eq!(broken.model["show_failed"], json!(true));
    // Repair storage, then Retry seeds the list.
    *broken.host.fail_reads.lock().unwrap() = false;
    home(&mut broken, "retry_init", "retry_button", json!({}));
    assert_eq!(broken.model["show_failed"], json!(false));
    assert_eq!(titles(&broken.model), SEEDED);
}

#[test]
fn save_appends_in_entry_order_and_closes_only_after_the_write() {
    let mut harness = Harness::new(Some("/"));
    home(&mut harness, "open_sheet", "add_button", DRAFTS());
    assert_eq!(harness.model["sheet_open"], json!(true));
    home(&mut harness, "save_location", "save_button", json!({
        "label": "  Office  ", "latitude": "48.60624", "longitude": "-121.33206"
    }));
    // The sheet closes after the confirmed write; the label is trimmed and the
    // coordinates round to four decimals.
    assert_eq!(harness.model["sheet_open"], json!(false));
    assert_eq!(harness.model["label_draft"], json!(""));
    assert_eq!(titles(&harness.model).len(), 6);
    assert_eq!(titles(&harness.model)[5], "Office · 48.6062, -121.3321");
    let stored: Vec<Value> =
        serde_json::from_str(&harness.host.stored("weather.locations.v1").unwrap()).unwrap();
    assert_eq!(stored[5]["label"], json!("Office"));
    assert_eq!(stored[5]["latitude"], json!(48.6062));
}

#[test]
fn validation_errors_keep_the_draft_open() {
    let mut harness = Harness::new(Some("/"));
    home(&mut harness, "open_sheet", "add_button", DRAFTS());
    // Blank latitude.
    home(&mut harness, "save_location", "save_button", json!({
        "label": "", "latitude": "", "longitude": "10"
    }));
    assert_eq!(harness.model["sheet_open"], json!(true));
    assert_eq!(harness.model["latitude_error"], json!("Enter a value."));
    assert_eq!(harness.model["sheet_status"], json!(""));
    // Nonnumeric longitude; the blank latitude error clears.
    home(&mut harness, "save_location", "save_button", json!({
        "label": "", "latitude": "10", "longitude": "abc"
    }));
    assert_eq!(harness.model["latitude_error"], json!(""));
    assert_eq!(harness.model["longitude_error"], json!("Enter a number."));
    // Out-of-range values.
    home(&mut harness, "save_location", "save_button", json!({
        "label": "", "latitude": "91", "longitude": "181"
    }));
    assert_eq!(harness.model["latitude_error"], json!("Latitude must be between -90 and 90."));
    assert_eq!(harness.model["longitude_error"], json!("Longitude must be between -180 and 180."));
    // A duplicate rounded pair is rejected beside the fields.
    home(&mut harness, "save_location", "save_button", json!({
        "label": "", "latitude": "47.6062", "longitude": "-122.3321"
    }));
    assert_eq!(harness.model["sheet_status"], json!("This location is already saved."));
    assert_eq!(harness.model["locations"].as_array().unwrap().len(), 5);
    // Cancel discards the draft.
    home(&mut harness, "close_sheet", "cancel_button", json!({}));
    assert_eq!(harness.model["sheet_open"], json!(false));
    assert_eq!(harness.model["sheet_status"], json!(""));
}

#[test]
fn a_failed_write_keeps_the_previous_list_and_explains() {
    let mut harness = Harness::new(Some("/"));
    home(&mut harness, "open_sheet", "add_button", DRAFTS());
    *harness.host.fail_writes.lock().unwrap() = true;
    home(&mut harness, "save_location", "save_button", json!({
        "label": "Office", "latitude": "10", "longitude": "20"
    }));
    // The sheet stays open with the explanation, and the list is unchanged.
    // (The draft text itself lives in the renderer, not in the model.)
    assert_eq!(harness.model["sheet_open"], json!(true));
    assert_eq!(harness.model["sheet_dismissible"], json!(true));
    assert_eq!(harness.model["sheet_status"], json!("The change did not save."));
    assert_eq!(titles(&harness.model).len(), 5);
    // Repair storage; the same draft now saves.
    *harness.host.fail_writes.lock().unwrap() = false;
    home(&mut harness, "save_location", "save_button", json!({
        "label": "Office", "latitude": "10", "longitude": "20"
    }));
    assert_eq!(harness.model["sheet_open"], json!(false));
    assert_eq!(titles(&harness.model).len(), 6);
}

#[test]
fn a_pending_write_blocks_other_mutations() {
    let mut harness = Harness::new(Some("/"));
    home(&mut harness, "open_sheet", "add_button", DRAFTS());
    // Start a save but do not complete its storage write yet.
    let batch = harness.dispatch(json!({
        "kind": "action",
        "pageInstanceId": harness.page,
        "name": "save_location",
        "surfaceId": "home",
        "sourceComponentId": "save_button",
        "context": {"label": "", "latitude": "10", "longitude": "20"},
    }));
    // The write is pending and the sheet already refuses dismissal.
    assert_eq!(batch["requests"][0]["kind"], json!("storageSet"));
    assert!(batch["messages"].to_string().contains("sheet_dismissible"));
    // A second open is ignored while busy: no model update at all.
    let ignored = harness.dispatch(json!({
        "kind": "action",
        "pageInstanceId": harness.page,
        "name": "open_sheet",
        "surfaceId": "home",
        "sourceComponentId": "add_button",
        "context": {"label": "", "latitude": "", "longitude": ""},
    }));
    assert!(ignored["messages"].as_array().unwrap().is_empty());
    // Finish the first write; the save completes and closes the sheet.
    harness.settle(batch);
    assert_eq!(harness.model["sheet_open"], json!(false));
    assert_eq!(harness.model["sheet_dismissible"], json!(true));
    assert_eq!(titles(&harness.model).len(), 6);
}

#[test]
fn stored_language_and_theme_restore_before_the_first_mount() {
    let host = Arc::new(FakeHost::default());
    host.seed("weather.language.v1", "\"es\"");
    host.seed("weather.theme.v1", "\"dark\"");
    let harness = Harness::with_host(Some("/"), host);
    // The initializer applied both before the first page mounted.
    assert_eq!(harness.model["labels"]["title"], json!("Ubicaciones guardadas"));
    assert_eq!(harness.theme.as_deref(), Some("dark"));
    // Rows and row actions are translated too.
    assert_eq!(
        harness.model["locations"][0]["delete_label"],
        json!("Eliminar Seattle · 47.6062, -122.3321")
    );
}