//! Session-level Location tests against the generated app, the fake host
//! storage, and the local fixture server.
//!
//! The fixture server keeps one request log, so the phases run as a single
//! sequential test: every phase clears the log, drives one flow, and asserts
//! exactly which requests the page made. Run `ttm check` before `cargo test`.

use crate::{test_harness::{FakeHost, Harness}, test_server};
use serde_json::{json, Value};
use std::sync::Arc;

/// The Seattle fixture coordinates as a deep-link segment.
const SEATTLE: &str = "476062_-1223321";
const SEATTLE_CACHE_KEY: &str = "weather.report.v2.476062_-1223321";

/// Open a location page at a segment over a fresh host. The Location page
/// spawns native tasks, so the harness must wait for their wakes.
fn open_location(path: &str, host: Arc<FakeHost>) -> Harness {
    let route = format!("/locations/{path}");
    Harness::async_with_host(Some(route.as_str()), host)
}

/// The NWS request paths the fixture server answered since the last clear.
/// The server only ever receives fixture routes, so no filter is needed.
fn nws_requests() -> Vec<String> {
    test_server::requests()
}

#[test]
fn report_cards_share_unpadded_column_layout() {
    // Column supports ChildList templates without List's extra web inset and gap.
    let screen: Value = serde_json::from_str(include_str!("[locationId].t.json")).unwrap();
    let components = screen["createSurface"]["components"].as_array().unwrap();
    let component = |id: &str| components.iter().find(|item| item["id"] == id).unwrap();
    assert_eq!(component("main_column")["component"], json!("Column"));
    assert_eq!(component("obs_column")["component"], json!("Column"));
    assert_eq!(component("obs_column")["children"], json!(["current_heading", "obs_card"]));
    assert_eq!(component("forecast")["component"], json!("Column"));
    assert_eq!(component("forecast")["children"], json!({
        "path": "/periods", "componentId": "period_card"
    }));
    assert_eq!(component("obs_card")["component"], json!("Card"));
    assert_eq!(component("period_card")["component"], json!("Card"));
}

#[test]
fn partial_observations_hide_missing_fields_and_localize_independent_readings() {
    use super::{Language, Model, Observation, Status, Update};
    // Older cached reports lack the optional fields. A blank description adds no separator.
    let mut observation: Observation = serde_json::from_value(json!({
        "station": "FHMC1", "timestamp": "", "icon": "", "text_description": "  ",
        "temperature": {"Fahrenheit": 63.6}
    })).unwrap();
    let language = Language::Spanish;
    let mut model = Model { labels: crate::labels::location(language), ..Default::default() };
    model.apply(Update::Observation(Some(observation.clone()), Status::Ready), language);
    assert_eq!(model.obs_text, "63.6 °F");
    assert!(!model.show_obs_icon && !model.show_obs_moisture && !model.show_obs_wind);

    // Humidity can arrive without dew point, and wind direction without speed.
    observation.temperature = None;
    observation.humidity_percent = Some(38.0);
    observation.wind_degrees = Some(270.0);
    model.apply(Update::Observation(Some(observation.clone()), Status::Ready), language);
    assert!(!model.show_obs_text);
    assert_eq!(model.obs_moisture, "Humedad 38%");
    assert_eq!(model.obs_wind, "Viento O");

    // Calm is a measurement, not a missing value. Ignore the bearing in this case.
    observation.humidity_percent = None;
    observation.dew_point = Some(crate::nws::Temperature::Celsius(0.0));
    observation.wind_mph = Some(0.0);
    model.apply(Update::Observation(Some(observation), Status::Ready), language);
    assert_eq!(model.obs_moisture, "Punto de rocío 32 °F");
    assert_eq!(model.obs_wind, "Viento 0 mph");
}

#[test]
fn stale_timestamp_stays_visible_while_refreshing_and_after_failure() {
    // Both sections share the same timestamp formatting and status transitions.
    let mut model = super::Model {
        labels: crate::labels::location(super::Language::default()),
        ..Default::default()
    };
    for status in [super::Status::Loading(Some(0)), super::Status::Failed(Some(0))] {
        model.apply(super::Update::Observation(None, status), super::Language::default());
        model.apply(super::Update::Forecast(None, status), super::Language::default());
        assert!(model.obs_status.starts_with("Updated 00:00 UTC."));
        assert!(model.forecast_status.starts_with("Updated 00:00 UTC."));
    }
}

#[test]
fn location_flows_against_the_fixture_server() {
    // Phase 1: a first visit with no cache requests every section, renders
    // one observation card plus 14 forecast cards, and caches the report.
    test_server::clear();
    let harness = open_location(SEATTLE, Arc::new(FakeHost::default()));
    assert_eq!(harness.model["header"], json!("Seattle · 47.6062, -122.3321"));
    assert_eq!(harness.model["show_error"], json!(false));
    // 20 C becomes 68 F, and the observation time keeps its zone visible.
    assert_eq!(harness.model["show_observation"], json!(true));
    assert_eq!(harness.model["obs_text"], json!("68 °F · Mostly cloudy"));
    assert_eq!(harness.model["obs_detail"], json!("Station KSEA · Observed 16:00 UTC"));
    assert_eq!(harness.model["periods"].as_array().unwrap().len(), 14);
    assert_eq!(harness.model["obs_status"], json!(""));
    assert_eq!(harness.model["forecast_status"], json!(""));
    // The coordinates, not a label or ID, reach NWS; each section is requested.
    let requests = nws_requests();
    assert!(requests.contains(&"/points/47.6062,-122.3321".to_owned()));
    assert!(requests.contains(&"/fixture/seattle/forecast".to_owned()));
    assert!(requests.contains(&"/fixture/seattle/stations".to_owned()));
    // The observation request is built from the first station's identifier.
    assert!(requests.contains(&"/stations/KSEA/observations/latest".to_owned()));
    // The report is cached under the location's key with its URLs and zone.
    let cached: Value =
        serde_json::from_str(&harness.host.stored(SEATTLE_CACHE_KEY).unwrap()).unwrap();
    assert_eq!(cached["time_zone"], json!("America/Los_Angeles"));
    assert_eq!(cached["forecast_url"], json!("https://api.weather.gov/fixture/seattle/forecast"));
    assert_eq!(cached["observation"]["data"]["station"], json!("KSEA"));

    // Phase 2: a restart with the fresh cache makes no weather requests.
    test_server::clear();
    let restarted = open_location(SEATTLE, Arc::clone(&harness.host));
    assert!(nws_requests().is_empty());
    assert_eq!(restarted.model["show_observation"], json!(true));
    assert_eq!(restarted.model["obs_text"], json!("68 °F · Mostly cloudy"));
    assert!(!restarted.model["periods"].as_array().unwrap().is_empty()
        || restarted.model["forecast_status"] == json!(""));

    // Phase 3: a corrupt cache entry is ignored without touching the list.
    test_server::clear();
    let host = Arc::new(FakeHost::default());
    host.seed(SEATTLE_CACHE_KEY, "{corrupt");
    let harness = open_location(SEATTLE, host);
    assert_eq!(harness.model["show_error"], json!(false));
    assert_eq!(harness.model["show_observation"], json!(true));
    assert_eq!(harness.model["periods"].as_array().unwrap().len(), 14);
    // The full pipeline ran because the cache was unusable.
    assert!(nws_requests().contains(&"/points/47.6062,-122.3321".to_owned()));

    // Phase 4: an expired section refreshes alone, from cached URLs.
    test_server::clear();
    let host = Arc::new(FakeHost::default());
    let first = open_location(SEATTLE, Arc::clone(&host));
    // Expire only the forecast section; the observation stays fresh.
    let mut cached: Value =
        serde_json::from_str(&first.host.stored(SEATTLE_CACHE_KEY).unwrap()).unwrap();
    cached["forecast"]["expires_at"] = json!(1);
    host.seed(SEATTLE_CACHE_KEY, &cached.to_string());
    test_server::clear();
    let reopened = open_location(SEATTLE, Arc::clone(&host));
    // Only the expired forecast is requested; points and observation stay.
    assert_eq!(nws_requests(), vec!["/fixture/seattle/forecast".to_owned()]);
    assert_eq!(reopened.model["periods"].as_array().unwrap().len(), 14);
    assert_eq!(reopened.model["obs_text"], json!("68 °F · Mostly cloudy"));

    // A station service error must not replace the cached observation with an empty list.
    let mut cached: Value = serde_json::from_str(&host.stored(SEATTLE_CACHE_KEY).unwrap()).unwrap();
    cached["observation"]["expires_at"] = json!(1);
    cached["stations_url"] = json!("https://api.weather.gov/fixture/unavailable/stations");
    host.seed(SEATTLE_CACHE_KEY, &cached.to_string());
    test_server::clear();
    let failed = open_location(SEATTLE, Arc::clone(&host));
    assert_eq!(nws_requests(), vec!["/fixture/unavailable/stations"]);
    assert_eq!(failed.model["obs_text"], "68 °F · Mostly cloudy");
    assert_eq!(failed.model["show_obs_retry"], true);
    assert_eq!(failed.model["show_observation"], true);
    let retained: Value = serde_json::from_str(&host.stored(SEATTLE_CACHE_KEY).unwrap()).unwrap();
    assert_eq!(retained["observation"], cached["observation"]);

    // Phase 5: malformed and out-of-range segments are rejected before any
    // request, with a Home action.
    test_server::clear();
    let invalid = open_location("not-an-id", Arc::new(FakeHost::default()));
    assert_eq!(invalid.model["show_error"], json!(true));
    assert_eq!(invalid.model["error_message"], json!("Invalid location"));
    assert!(nws_requests().is_empty());
    let out_of_range = open_location("9999999_0", Arc::new(FakeHost::default()));
    assert_eq!(out_of_range.model["error_message"], json!("Invalid location"));
    assert!(nws_requests().is_empty());

    // Phase 6: a point without coverage explains and offers Home.
    test_server::clear();
    // 24, -150 is valid but unmapped, so the fixture server answers 404.
    let uncovered = open_location("240000_-1500000", Arc::new(FakeHost::default()));
    assert_eq!(uncovered.model["show_error"], json!(true));
    assert_eq!(
        uncovered.model["error_message"],
        json!("The National Weather Service has no coverage for this location.")
    );
    assert_eq!(nws_requests(), vec!["/points/24,-150".to_owned()]);

    // Phase 7: a failed observation keeps the forecast usable and offers
    // Retry without deleting the location.
    test_server::clear();
    // The broken fixture answers its observation path with 404.
    let broken = open_location("418781_-876298", Arc::new(FakeHost::default()));
    assert_eq!(broken.model["periods"].as_array().unwrap().len(), 14);
    assert_eq!(broken.model["forecast_status"], json!(""));
    assert_eq!(
        broken.model["obs_status"],
        json!("Current conditions could not be loaded. Select Retry to try again.")
    );
    assert_eq!(broken.model["show_obs_retry"], json!(true));
    assert_eq!(broken.model["show_observation"], json!(false));
    // The saved location is never deleted by a failure.
    let list: Value =
        serde_json::from_str(&broken.host.stored("weather.locations.v1").unwrap()).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 5);

    // Phase 8: an unsaved deep link works and caches in memory only.
    test_server::clear();
    // Las Vegas is a valid point that is not in the saved list.
    let unsaved = open_location("361699_-1151398", Arc::new(FakeHost::default()));
    assert_eq!(unsaved.model["header"], json!("36.1699, -115.1398"));
    assert_eq!(unsaved.model["show_observation"], json!(true));
    // No cache key is written for an unsaved location.
    assert!(unsaved
        .host
        .stored("weather.report.v2.361699_-1151398")
        .is_none());
    // Opening a link does not change the saved list.
    let list: Value =
        serde_json::from_str(&unsaved.host.stored("weather.locations.v1").unwrap()).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 5);

    // Phase 9: section states follow the session language.
    let host = Arc::new(FakeHost::default());
    host.seed("weather.language.v1", "\"es\"");
    let translated = open_location("418781_-876298", host);
    assert_eq!(
        translated.model["obs_status"],
        json!("No se pudieron cargar las condiciones actuales. Selecciona Reintentar para volver a intentar.")
    );
    // The forecast cards and headings are Spanish too.
    assert!(translated.model["periods"][0]["wind"]
        .as_str()
        .unwrap()
        .starts_with("Viento"));
}