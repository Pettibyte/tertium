//! Session-level Settings tests: language application, theme toggling, and
//! both preferences' persistence and restore.

use crate::test_harness::{FakeHost, Harness};
use serde_json::json;
use std::sync::Arc;

/// Open the Settings page over a fresh host.
fn settings() -> Harness {
    Harness::new(Some("/settings"))
}

#[test]
fn applying_a_language_updates_the_session_and_stores_the_choice() {
    let mut harness = settings();
    // The default session is English.
    assert_eq!(harness.model["labels"]["language"], json!("Language"));
    harness.action(
        "settings",
        "apply_language",
        "apply_language",
        json!({"language": ["es"]}),
    );
    // Every Settings string switched, and the picker shows the choice.
    assert_eq!(harness.model["labels"]["language"], json!("Idioma"));
    assert_eq!(harness.model["language"], json!(["es"]));
    // The session language tag and drawer labels followed.
    // The host stores JSON text, so decode rather than compare raw.
    let stored: String =
        serde_json::from_str(&harness.host.stored("weather.language.v1").unwrap()).unwrap();
    assert_eq!(stored, "es");
    assert_eq!(harness.drawer_labels.unwrap()["entries"]["/settings"], "Ajustes");
    // A restart restores Spanish, including a direct visit.
    let restarted = Harness::with_host(Some("/settings"), harness.host);
    assert_eq!(restarted.model["labels"]["language"], json!("Idioma"));
}

#[test]
fn an_unknown_picker_value_keeps_the_current_language() {
    let mut harness = settings();
    harness.action(
        "settings",
        "apply_language",
        "apply_language",
        json!({"language": ["de"]}),
    );
    // Only en and es are explicit choices; anything else is ignored.
    assert_eq!(harness.model["labels"]["language"], json!("Language"));
    assert!(harness.host.stored("weather.language.v1").is_none());
}

#[test]
fn the_theme_toggle_applies_and_stores_each_change() {
    let mut harness = settings();
    // System start reads as off.
    assert_eq!(harness.model["dark_label"], json!("Dark mode: off"));
    assert!(harness.theme.is_none());
    // The first change applies dark and stores it.
    harness.action("settings", "toggle_theme", "dark_button", json!({}));
    assert_eq!(harness.model["dark_label"], json!("Dark mode: on"));
    assert_eq!(harness.theme.as_deref(), Some("dark"));
    let stored: String =
        serde_json::from_str(&harness.host.stored("weather.theme.v1").unwrap()).unwrap();
    assert_eq!(stored, "dark");
    // The next change applies light.
    harness.action("settings", "toggle_theme", "dark_button", json!({}));
    assert_eq!(harness.model["dark_label"], json!("Dark mode: off"));
    assert_eq!(harness.theme.as_deref(), Some("light"));
    let stored: String =
        serde_json::from_str(&harness.host.stored("weather.theme.v1").unwrap()).unwrap();
    assert_eq!(stored, "light");
}

#[test]
fn a_theme_that_could_not_save_still_applies_and_explains() {
    let mut harness = settings();
    *harness.host.fail_writes.lock().unwrap() = true;
    harness.action("settings", "toggle_theme", "dark_button", json!({}));
    // The session changed and the user is told the choice did not save.
    assert_eq!(harness.theme.as_deref(), Some("dark"));
    assert_eq!(
        harness.model["theme_status"],
        json!("The theme applied for this session, but did not save.")
    );
    // The stored choice is untouched.
    assert!(harness.host.stored("weather.theme.v1").is_none());
}

#[test]
fn cache_cleanup_reports_partial_failure_and_can_retry() {
    // The first failure must not prevent removal of a later city's report.
    let mut harness = settings();
    let seattle = "weather.report.v2.476062_-1223321";
    let chicago = "weather.report.v2.418781_-876298";
    harness.host.seed(seattle, "{}");
    harness.host.seed(chicago, "{}");
    *harness.host.fail_remove.lock().unwrap() = Some(seattle.into());
    harness.action("settings", "clear_cache", "clear_cache_button", json!({}));
    assert_eq!(harness.model["cache_status"], "Could not clear all cached weather data.");
    assert!(harness.host.stored(seattle).is_some());
    assert!(harness.host.stored(chicago).is_none());

    // Once storage recovers, the same action clears the remaining report.
    *harness.host.fail_remove.lock().unwrap() = None;
    harness.action("settings", "clear_cache", "clear_cache_button", json!({}));
    assert_eq!(harness.model["cache_status"], "Cached weather data cleared.");
    assert!(harness.host.stored(seattle).is_none());
}

#[test]
fn cache_cleanup_distinguishes_an_unreadable_list_from_an_empty_list() {
    // A failed startup read leaves the saved keys unknown.
    let mut failed = Harness::with_failing_reads(Some("/settings"));
    failed.action("settings", "clear_cache", "clear_cache_button", json!({}));
    assert_eq!(failed.model["cache_status"], "Could not clear all cached weather data.");

    // A known empty list has no saved reports to remove.
    let host = Arc::new(FakeHost::default());
    host.seed("weather.locations.v1", "[]");
    let mut empty = Harness::with_host(Some("/settings"), host);
    empty.action("settings", "clear_cache", "clear_cache_button", json!({}));
    assert_eq!(empty.model["cache_status"], "Cached weather data cleared.");
}

#[test]
fn a_stored_theme_restores_before_the_first_mount() {
    let host = Arc::new(FakeHost::default());
    host.seed("weather.theme.v1", "\"dark\"");
    let harness = Harness::with_host(Some("/settings"), host);
    assert_eq!(harness.theme.as_deref(), Some("dark"));
    assert_eq!(harness.model["dark_label"], json!("Dark mode: on"));
}