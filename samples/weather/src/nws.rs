//! The NWS client and response types, separate from the page models.
//!
//! One request shape serves both targets: native builds run on a shared
//! Tokio runtime with the app's identification header, while the browser
//! build awaits fetch directly with the browser default user agent. No
//! proxy is used for data or icons.

use std::future::Future;
use serde_json::Value;
use tertium::serde::{Deserialize, Serialize};

/// The production API origin. The spec's placeholder deployment domain is
/// separate; NWS data always comes from here.
pub const API_BASE: &str = "https://api.weather.gov";

/// Why an NWS request failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NwsError {
    /// HTTP 404: the point has no coverage, or the resource is gone.
    NotFound,
    /// A network, service, or parse failure. Retry without deleting anything.
    Unavailable,
}

/// The typed subset of the points response the app needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct Points {
    /// Day/night forecast URL, when the point is covered.
    pub forecast: Option<String>,
    /// Observation stations URL, distance-ordered.
    pub observation_stations: Option<String>,
    /// IANA time zone of the location, from NWS.
    pub time_zone: String,
}

/// One forecast period, in the fields the cards render.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde", rename_all = "camelCase")]
pub struct Period {
    /// The NWS name, kept as a fallback heading.
    pub name: String,
    /// ISO-8601 start with the location's numeric offset.
    pub start_time: String,
    /// ISO-8601 end with the location's numeric offset.
    pub end_time: String,
    /// True for a daytime period.
    pub is_daytime: bool,
    /// Temperature in the supplied unit.
    pub temperature: f64,
    /// "F" for the day/night forecast.
    pub temperature_unit: String,
    /// Cardinal string such as "S".
    pub wind_direction: String,
    /// Speed string such as "14 mph", passed through as supplied.
    pub wind_speed: String,
    /// Icon URL, used as supplied.
    pub icon: String,
    /// Short forecast text, translated locally when known.
    pub short_forecast: String,
    /// Detailed forecast sentence, rendered as supplied (not translated).
    #[serde(default)]
    pub detailed_forecast: String,
}

/// The day/night forecast, in NWS order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct Forecast {
    /// At most the periods NWS supplied; the page caps at 14.
    pub periods: Vec<Period>,
}

/// One temperature measurement in its reported unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub enum Temperature {
    /// Degrees Celsius, converted to Fahrenheit for display.
    Celsius(f64),
    /// Degrees Fahrenheit, displayed as supplied.
    Fahrenheit(f64),
}

impl Temperature {
    /// Fahrenheit for display, from the reported unit.
    pub fn fahrenheit(self) -> f64 {
        match self {
            Self::Celsius(value) => value * 9.0 / 5.0 + 32.0,
            Self::Fahrenheit(value) => value,
        }
    }
}

/// The latest station measurement, in the fields the cards render.
/// A null measurement stays unavailable, never zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct Observation {
    /// The station that reported the measurement, from the request.
    pub station: String,
    /// Provider's display name, when supplied alongside the identifier.
    pub station_name: Option<String>,
    /// ISO-8601 timestamp with its own numeric offset.
    pub timestamp: String,
    /// Station description, translated locally when known.
    pub text_description: String,
    /// Icon URL, used as supplied.
    pub icon: String,
    /// The measured temperature, when available.
    pub temperature: Option<Temperature>,
    /// Relative humidity as a percentage, not a fraction.
    pub humidity_percent: Option<f64>,
    /// Dew point in its reported temperature unit.
    pub dew_point: Option<Temperature>,
    /// Direction the wind comes from, in degrees clockwise from north.
    pub wind_degrees: Option<f64>,
    /// Wind speed converted from the reported unit to miles per hour.
    pub wind_mph: Option<f64>,
}

/// A typed result with the freshness NWS reported for it.
pub struct Fresh<T> {
    /// The decoded values.
    pub data: T,
    /// Epoch seconds when the data expires; None when NWS sent no max-age.
    pub expires_at: Option<i64>,
}

/// One typed slice of the NWS surface the cards need. The live client and the
/// test fixture server both implement it, so page logic never changes shape.
pub trait NwsApi {
    /// Request the forecast point for coordinates, never a label or ID.
    fn points(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> impl Future<Output = Result<Points, NwsError>>;

    /// Request the day/night forecast from its URL.
    fn forecast(&self, url: &str) -> impl Future<Output = Result<Fresh<Forecast>, NwsError>>;

    /// Request the distance-ordered station list.
    fn stations(&self, url: &str) -> impl Future<Output = Result<Vec<String>, NwsError>>;

    /// Request the latest observation from one station.
    fn latest(&self, station: &str) -> impl Future<Output = Result<Fresh<Observation>, NwsError>>;
}

/// The live NWS source.
pub struct LiveNws {
    base: String,
}

impl LiveNws {
    /// The iOS simulator and the Windows host can redirect requests through
    /// `TERTIUM_NWS_BASE` so their offline harnesses reach the fixtures.
    /// Devices and browsers always use the production API.
    #[cfg(not(test))]
    pub fn from_env() -> Self {
        #[cfg(any(all(target_os = "ios", target_env = "sim"), target_os = "windows"))]
        if let Ok(base) = std::env::var("TERTIUM_NWS_BASE") {
            return Self::at(&base);
        }
        Self::at(API_BASE)
    }

    /// Build a source at an explicit base, such as a local fixture server.
    pub fn at(base: &str) -> Self {
        Self { base: base.trim_end_matches('/').to_owned() }
    }


    /// Keep the path of an absolute NWS URL and join it onto this base.
    fn resolve(&self, url: &str) -> String {
        match url.find("://") {
            Some(scheme) => match url[scheme + 3..].find('/') {
                Some(path) => format!("{}{}", self.base, &url[scheme + 3 + path..]),
                None => self.base.clone(),
            },
            // A relative URL is already base-relative.
            None => url.to_owned(),
        }
    }
}

/// One successful response and its freshness expiry.
struct NwsBody {
    body: Value,
    /// Epoch seconds when the data expires, when NWS sent max-age.
    expires_at: Option<i64>,
}

impl LiveNws {
    /// One GET through the target's execution model.
    async fn get(&self, url: &str) -> Result<NwsBody, NwsError> {
        let url = self.resolve(url);
        let request = client().get(&url);
        // Native: run on the shared runtime and await the join handle.
        #[cfg(not(target_arch = "wasm32"))]
        let received = nws_runtime::spawn(request.send())
            .await
            .map_err(|_| NwsError::Unavailable)?;
        // The browser drives fetch directly.
        #[cfg(target_arch = "wasm32")]
        let received = request.send().await;
        let response = received.map_err(|_| NwsError::Unavailable)?;
        // An error document is never an empty station list. Preserve the previous report.
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(NwsError::NotFound);
        }
        if !response.status().is_success() {
            return Err(NwsError::Unavailable);
        }
        let expires_at = max_age(response.headers()).map(|age| crate::time::now_epoch() + age);
        let body = response.json().await.map_err(|_| NwsError::Unavailable)?;
        Ok(NwsBody { body, expires_at })
    }
}

impl NwsApi for LiveNws {
    /// Request the point; a 404 there means the point is not covered.
    fn points(&self, latitude: f64, longitude: f64) -> impl Future<Output = Result<Points, NwsError>> {
        async move {
            let url = format!("{API_BASE}/points/{latitude},{longitude}");
            let body = self.get(&url).await?;
            points_from(&body.body).ok_or(NwsError::Unavailable)
        }
    }

    /// Follow the forecast URL and map the supplied periods.
    fn forecast(&self, url: &str) -> impl Future<Output = Result<Fresh<Forecast>, NwsError>> {
        async move {
            let body = self.get(url).await?;
            let data = forecast_from(&body.body).ok_or(NwsError::Unavailable)?;
            Ok(Fresh { data, expires_at: body.expires_at })
        }
    }

    /// Follow the stations URL and keep the distance order. A 404 here is a
    /// failure, not an empty list: only a points 404 means no coverage.
    fn stations(&self, url: &str) -> impl Future<Output = Result<Vec<String>, NwsError>> {
        async move {
            let body = self.get(url).await?;
            stations_from(&body.body).ok_or(NwsError::Unavailable)
        }
    }

    /// Request the latest observation from the first station in the list.
    fn latest(&self, station: &str) -> impl Future<Output = Result<Fresh<Observation>, NwsError>> {
        async move {
            let url = format!("{API_BASE}/stations/{station}/observations/latest");
            let body = self.get(&url).await?;
            let mut data = observation_from(&body.body, station).ok_or(NwsError::Unavailable)?;
            // The station identity comes from the request, not the body.
            data.station = station.to_owned();
            Ok(Fresh { data, expires_at: body.expires_at })
        }
    }
}

/// At most this many forecast periods are presented.
pub const MAX_PERIODS: usize = 14;

/// The HTTP client. Native requests carry the spec's identification header;
/// the browser keeps its default user agent.
fn client() -> reqwest::Client {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
        CLIENT
            .get_or_init(|| {
                reqwest::Client::builder()
                    .user_agent("Tertium github.com/Pettibyte/tertium/")
                    .build()
                    .unwrap_or_default()
            })
            .clone()
    }
    #[cfg(target_arch = "wasm32")]
    {
        reqwest::Client::new()
    }
}

/// Run one request on the shared native runtime, per the async I/O guide.
#[cfg(not(target_arch = "wasm32"))]
mod nws_runtime {
    use std::sync::OnceLock;

    /// Spawn on the process-wide runtime and return its join handle.
    pub(super) fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send,
    {
        static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
        let runtime = RUNTIME.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("the shared Tokio runtime starts")
        });
        runtime.handle().spawn(future)
    }
}

/// Read the max-age seconds from a cache-control header, if present.
/// `s-maxage` is a different directive and must not match.
fn max_age(headers: &reqwest::header::HeaderMap) -> Option<i64> {
    let value = headers.get(reqwest::header::CACHE_CONTROL)?.to_str().ok()?;
    value.split(',').find_map(|token| {
        let (name, rest) = token.trim().split_once('=')?;
        if !name.eq_ignore_ascii_case("max-age") {
            return None;
        }
        rest.trim().parse().ok()
    })
}

/// One optional string field.
fn string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The typed subset of the points response the app needs.
fn points_from(body: &Value) -> Option<Points> {
    let properties = body.get("properties")?;
    Some(Points {
        forecast: string(properties, "forecast"),
        observation_stations: string(properties, "observationStations"),
        time_zone: string(properties, "timeZone")?,
    })
}

/// Map the forecast periods, keeping NWS order and capping the count.
fn forecast_from(body: &Value) -> Option<Forecast> {
    let periods = body.get("properties")?.get("periods")?.as_array()?;
    let periods = periods
        .iter()
        .take(MAX_PERIODS)
        .filter_map(|period| serde_json::from_value(period.clone()).ok())
        .collect();
    Some(Forecast { periods })
}

/// The stations in distance order, as supplied.
fn stations_from(body: &Value) -> Option<Vec<String>> {
    body.get("features")?.as_array()?.iter().map(|feature| {
        string(feature.get("properties")?, "stationIdentifier")
    }).collect()
}

/// Read a measurement only when the provider supplies both a unit and a number.
fn measurement<'a>(properties: &'a Value, key: &str) -> Option<(&'a str, f64)> {
    let field = properties.get(key)?;
    Some((field.get("unitCode")?.as_str()?, field.get("value")?.as_f64()?))
}

/// Temperature and dew point share the same unit codes.
fn temperature(properties: &Value, key: &str) -> Option<Temperature> {
    match measurement(properties, key)? {
        ("wmoUnit:degC", value) => Some(Temperature::Celsius(value)),
        ("wmoUnit:degF", value) => Some(Temperature::Fahrenheit(value)),
        _ => None,
    }
}

/// The latest observation. Null or unknown measurements stay unavailable.
fn observation_from(body: &Value, station: &str) -> Option<Observation> {
    let properties = body.get("properties")?;
    Some(Observation {
        station: station.to_owned(),
        timestamp: string(properties, "timestamp").unwrap_or_default(),
        text_description: string(properties, "textDescription").unwrap_or_default(),
        icon: string(properties, "icon").unwrap_or_default(),
        station_name: string(properties, "stationName").filter(|s| !s.trim().is_empty()),
        temperature: temperature(properties, "temperature"),
        dew_point: temperature(properties, "dewpoint"),
        humidity_percent: match measurement(properties, "relativeHumidity") {
            Some(("wmoUnit:percent", value)) if (0.0..=100.0).contains(&value) => Some(value),
            _ => None,
        },
        wind_degrees: match measurement(properties, "windDirection") {
            Some(("wmoUnit:degree_(angle)", value)) if (0.0..=360.0).contains(&value) => Some(value),
            _ => None,
        },
        wind_mph: match measurement(properties, "windSpeed") {
            Some(("wmoUnit:km_h-1", value)) => Some(value / 1.609344),
            Some(("wmoUnit:m_s-1", value)) => Some(value / 0.44704),
            Some(("wmoUnit:mi_h-1", value)) => Some(value),
            _ => None,
        }.filter(|speed| *speed >= 0.0),
    })
}
/// The NWS source the pages use. Production builds use the live API, with
/// the native `TERTIUM_NWS_BASE` seam for the iOS simulator and Windows
/// host harnesses.
#[cfg(not(test))]
pub fn source() -> LiveNws {
    LiveNws::from_env()
}

/// Test builds serve the bundled fixtures from the local fixture server,
/// so generated host tests never need live NWS access.
#[cfg(test)]
pub fn source() -> LiveNws {
    LiveNws::at(&crate::test_server::base())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolve_keeps_the_path_and_joins_the_base() {
        let live = LiveNws::at(API_BASE);
        // A live URL resolves onto itself.
        assert_eq!(
            live.resolve("https://api.weather.gov/gridpoints/SEW/125,68/forecast"),
            "https://api.weather.gov/gridpoints/SEW/125,68/forecast"
        );
        // A redirected base keeps the path, which is how offline fixtures work.
        let fixture = LiveNws::at("http://127.0.0.1:8080/");
        assert_eq!(
            fixture.resolve("https://api.weather.gov/gridpoints/SEW/125,68/forecast"),
            "http://127.0.0.1:8080/gridpoints/SEW/125,68/forecast"
        );
    }

    #[test]
    fn max_age_reads_only_the_directive() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::CACHE_CONTROL,
            "public, max-age=57488, s-maxage=86400".parse().unwrap(),
        );
        assert_eq!(max_age(&headers), Some(57488));
        // Without the header the section is stale on the next visit.
        assert_eq!(max_age(&reqwest::header::HeaderMap::new()), None);
    }

    #[test]
    fn points_map_the_typed_subset() {
        let body = json!({"properties": {
            "forecast": "https://api.weather.gov/f",
            "observationStations": "https://api.weather.gov/s",
            "timeZone": "America/Los_Angeles",
            "forecastHourly": "https://api.weather.gov/h"
        }});
        let points = points_from(&body).unwrap();
        assert_eq!(points.forecast.as_deref(), Some("https://api.weather.gov/f"));
        assert_eq!(points.time_zone, "America/Los_Angeles");
        // A missing time zone is unusable, not empty.
        assert!(points_from(&json!({"properties": {}})).is_none());
    }

    #[test]
    fn forecast_caps_periods_and_keeps_order() {
        let periods: Vec<_> = (0..20)
            .map(|n| json!({"name": format!("P{n}"), "startTime": "s", "endTime": "e",
                             "isDaytime": true, "temperature": 60, "temperatureUnit": "F",
                             "windDirection": "S", "windSpeed": "5 mph", "icon": "i",
                             "shortForecast": "s"}))
            .collect();
        let body = json!({"properties": {"periods": periods}});
        let forecast = forecast_from(&body).unwrap();
        assert_eq!(forecast.periods.len(), MAX_PERIODS);
        assert_eq!(forecast.periods[0].name, "P0");
        assert_eq!(forecast.periods[13].wind_speed, "5 mph");
    }

    #[test]
    fn stations_keep_the_distance_order() {
        let body = json!({"features": [
            {"properties": {"stationIdentifier": "KBFI"}},
            {"properties": {"stationIdentifier": "KSEA"}}
        ]});
        assert_eq!(stations_from(&body).unwrap(), vec!["KBFI", "KSEA"]);
        // An empty station list is not an error; the forecast stays visible.
        assert_eq!(stations_from(&json!({"features": []})), Some(vec![]));
        assert_eq!(stations_from(&json!({"status": 503})), None);
    }

    #[test]
    fn observation_conversions_and_nulls() {
        let celsius = json!({"properties": {
            "timestamp": "2026-12-14T16:00:00+00:00",
            "textDescription": "Mostly cloudy",
            "icon": "https://api.weather.gov/icons/x",
            "temperature": {"unitCode": "wmoUnit:degC", "value": 20}
        }});
        let observation = observation_from(&celsius, "KSEA").unwrap();
        assert_eq!(observation.station, "KSEA");
        assert_eq!(observation.temperature, Some(Temperature::Celsius(20.0)));
        // 20 C is 68 F, matching the spec's example card.
        assert_eq!(observation.temperature.unwrap().fahrenheit(), 68.0);
        // A null measurement is unavailable, never zero.
        let null = json!({"properties": {"temperature": {"unitCode": "wmoUnit:degC", "value": null}}});
        assert_eq!(observation_from(&null, "K").unwrap().temperature, None);
        // An unknown unit is unavailable too.
        let unknown = json!({"properties": {"temperature": {"unitCode": "wmoUnit:degK", "value": 1}}});
        assert_eq!(observation_from(&unknown, "K").unwrap().temperature, None);
        let fahrenheit = json!({"properties": {"temperature": {"unitCode": "wmoUnit:degF", "value": 50}}});
        assert_eq!(observation_from(&fahrenheit, "K").unwrap().temperature.unwrap().fahrenheit(), 50.0);
    }
}
