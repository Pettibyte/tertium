//! Saved-location values, storage keys, and the deep-link ID format.
//!
//! This module owns the persisted shapes and their identity rules. It performs
//! no host calls and no network access, so every rule here is unit-testable.

// The sample takes Serde through the Tertium reexport; there is no direct serde dependency.
use tertium::serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::future::Future;
use tertium::StorageError;

/// Storage key for the ordered saved-location list.
pub const LOCATIONS_KEY: &str = "weather.locations.v1";
/// Storage key for the explicit language choice.
pub const LANGUAGE_KEY: &str = "weather.language.v1";
/// Storage key for the explicit appearance choice.
pub const THEME_KEY: &str = "weather.theme.v1";
/// Storage key prefix for one cached report per location ID. Bumped to v2
/// when `Period` gained `detailed_forecast`; v1 entries lack the field and
/// would render a blank detail line, so they are deliberately ignored.
pub const REPORT_PREFIX: &str = "weather.report.v2.";

/// The key of a cached report for one location ID.
pub fn report_key(location_id: &LocationId) -> String {
    format!("{REPORT_PREFIX}{location_id}")
}

/// Degrees rounded to four decimal places, encoded as signed ten-thousandths.
///
/// One type formats and parses the deep-link segment and the NWS request
/// coordinates, so display, comparison, and requests never diverge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LocationId {
    latitude: i32,
    longitude: i32,
}

impl LocationId {
    /// Ten-thousandths of one degree; the smallest stored resolution.
    const SCALE: i32 = 10_000;
    /// Inclusive latitude bound in ten-thousandths.
    pub const MAX_LATITUDE: i32 = 90 * Self::SCALE;
    /// Inclusive longitude bound in ten-thousandths.
    pub const MAX_LONGITUDE: i32 = 180 * Self::SCALE;

    /// Parse a draft latitude, or the reason it was rejected.
    pub fn parse_latitude(text: &str) -> Result<f64, CoordError> {
        parse_coordinate(text, Self::MAX_LATITUDE)
    }

    /// Parse a draft longitude, or the reason it was rejected.
    pub fn parse_longitude(text: &str) -> Result<f64, CoordError> {
        parse_coordinate(text, Self::MAX_LONGITUDE)
    }

    /// Round a degree value to four decimal places, half away from zero.
    ///
    /// Negative zero collapses to zero so display never shows `-0`.
    pub fn round4(value: f64) -> f64 {
        let rounded = (value * Self::SCALE as f64).round() / Self::SCALE as f64;
        if rounded == 0.0 {
            0.0
        } else {
            rounded
        }
    }

    /// Build an ID from degree values, or `None` when they are not finite or
    /// out of range. The caller's values are rounded before encoding.
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        if !latitude.is_finite() || !longitude.is_finite() {
            return None;
        }
        let lat = Self::round4(latitude);
        let lon = Self::round4(longitude);
        let lat_ticks = (lat * Self::SCALE as f64).round() as i32;
        let lon_ticks = (lon * Self::SCALE as f64).round() as i32;
        if lat_ticks.abs() > Self::MAX_LATITUDE || lon_ticks.abs() > Self::MAX_LONGITUDE {
            return None;
        }
        Some(Self { latitude: lat_ticks, longitude: lon_ticks })
    }

    /// Parse a deep-link segment: signed latitude ticks, `_`, signed longitude
    /// ticks. Rejects blank, malformed, and out-of-range text before any use.
    pub fn parse(segment: &str) -> Option<Self> {
        let (lat, lon) = segment.split_once('_')?;
        let id = Self {
            latitude: parse_ticks(lat)?,
            longitude: parse_ticks(lon)?,
        };
        (id.latitude.abs() <= Self::MAX_LATITUDE
            && id.longitude.abs() <= Self::MAX_LONGITUDE)
            .then_some(id)
    }

    /// Format as the deep-link segment, latitude first.
    pub fn as_segment(&self) -> String {
        format!("{}_{}", self.latitude, self.longitude)
    }

    /// Latitude in degrees, always with at most four decimal places.
    pub fn latitude(&self) -> f64 {
        self.latitude as f64 / Self::SCALE as f64
    }

    /// Longitude in degrees, always with at most four decimal places.
    pub fn longitude(&self) -> f64 {
        self.longitude as f64 / Self::SCALE as f64
    }

    /// Display coordinates trimmed to the stored precision, e.g. `47.6062, -122.3321`.
    pub fn display(&self) -> String {
        format!("{}, {}", trim(self.latitude()), trim(self.longitude()))
    }
}

impl std::fmt::Display for LocationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.as_segment())
    }
}

/// One strict decimal integer: an optional minus sign followed by digits.
fn parse_ticks(text: &str) -> Option<i32> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Trim trailing zeros from a degree value for display without locale input.
fn trim(value: f64) -> String {
    // Four decimals cover every stored value; trim keeps whole degrees clean.
    let text = format!("{value:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The display language. English remains until the user picks explicitly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub enum Language {
    /// The default until an explicit choice is stored.
    #[default]
    #[serde(rename = "en")]
    English,
    /// Spanish.
    #[serde(rename = "es")]
    Spanish,
}

impl Language {
    /// The storage and `set_language_tag` code.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
        }
    }

    /// Map a stored code, rejecting anything that is not an explicit choice.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            _ => None,
        }
    }
}

/// The explicit appearance choice. System mode is the absence of a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde", rename_all = "lowercase")]
pub enum StoredTheme {
    /// Always use the light palette.
    Light,
    /// Always use the dark palette.
    Dark,
}

impl StoredTheme {
    /// The session theme this stored choice applies.
    pub fn theme_mode(self) -> tertium::ThemeMode {
        match self {
            Self::Light => tertium::ThemeMode::Light,
            Self::Dark => tertium::ThemeMode::Dark,
        }
    }

    /// The inverse choice, used by the Settings toggle.
    pub fn flipped(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// One saved location. Labels are user text and never translated.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct SavedLocation {
    /// Optional local name, e.g. "Office".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Latitude in degrees, stored rounded to four decimals.
    pub latitude: f64,
    /// Longitude in degrees, stored rounded to four decimals.
    pub longitude: f64,
}

impl SavedLocation {
    /// The stable ID derived from the stored coordinates.
    pub fn id(&self) -> Option<LocationId> {
        LocationId::new(self.latitude, self.longitude)
    }

    /// A record is valid when its coordinates are finite and in range.
    pub fn is_valid(&self) -> bool {
        self.id().is_some()
    }

    /// The picker/header display: the label when present, otherwise coordinates.
    pub fn title(&self) -> String {
        match self.label.as_deref().map(str::trim) {
            Some(label) if !label.is_empty() => format!("{label} · {}", self.coords()),
            _ => self.coords(),
        }
    }

    /// The coordinate display, independent of language.
    pub fn coords(&self) -> String {
        LocationId::new(self.latitude, self.longitude)
            .map_or_else(|| format!("{} {}", self.latitude, self.longitude), |id| id.display())
    }
}

/// The five first-launch cities, in the specification's order.
pub fn seed() -> Vec<SavedLocation> {
    [
        ("Seattle", 47.6062, -122.3321),
        ("Los Angeles", 34.0522, -118.2437),
        ("Chicago", 41.8781, -87.6298),
        ("New York", 40.7128, -74.006),
        ("Miami", 25.7617, -80.1918),
    ]
    .into_iter()
    .map(|(label, latitude, longitude)| SavedLocation {
        label: Some(label.to_owned()),
        latitude,
        longitude,
    })
    .collect()
}

/// Why loading or changing the saved list failed.
#[derive(Debug)]
pub enum FlowError {
    /// The host storage call failed.
    Storage(StorageError),
    /// The stored list decoded, but a record's coordinates are not usable.
    /// A failed read or an invalid record never means the key is absent.
    InvalidRecord,
}

impl From<StorageError> for FlowError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl std::fmt::Display for FlowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => write!(f, "Storage failed: {error}"),
            Self::InvalidRecord => f.write_str("The stored list contains an invalid record"),
        }
    }
}

impl std::error::Error for FlowError {}

/// The typed key-value surface the app flows use.
///
/// The production store wraps the host's namespaced storage. Tests supply an
/// in-memory store so read failures, decode failures, and quota failures are
/// injectable without a browser or device.
pub trait Store {
    /// Read a typed value. An absent key returns `Ok(None)`; a decode failure is an error.
    fn get<T: DeserializeOwned>(
        &self,
        key: &str,
    ) -> impl Future<Output = Result<Option<T>, StorageError>>;

    /// Encode and store a value. Success means the host accepted the write.
    fn set<T: Serialize + ?Sized>(
        &self,
        key: &str,
        value: &T,
    ) -> impl Future<Output = Result<(), StorageError>>;

    /// Remove a value. An absent key also returns success.
    fn remove(&self, key: &str) -> impl Future<Output = Result<(), StorageError>>;
}

/// The production store over the host's key-value API.
pub struct HostStore<'a>(pub &'a tertium::Storage);

impl Store for HostStore<'_> {
    /// Delegate to the host with identical semantics.
    async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, StorageError> {
        self.0.get(key).await
    }

    /// Delegate to the host with identical semantics.
    async fn set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<(), StorageError> {
        self.0.set(key, value).await
    }

    /// Delegate to the host with identical semantics.
    async fn remove(&self, key: &str) -> Result<(), StorageError> {
        self.0.remove(key).await
    }
}

/// Read the saved list, seeding the five cities only when the key is absent.
///
/// A failed read or an invalid record is an error, never an empty list: the
/// caller shows Retry and blocks mutations, and deleted cities never return.
pub async fn load_or_seed<S: Store>(store: &S) -> Result<Vec<SavedLocation>, FlowError> {
    if let Some(list) = store.get::<Vec<SavedLocation>>(LOCATIONS_KEY).await? {
        if list.iter().all(SavedLocation::is_valid) {
            return Ok(list);
        }
        return Err(FlowError::InvalidRecord);
    }
    // First launch: persist the five cities in order, without a network request.
    let cities = seed();
    store.set(LOCATIONS_KEY, &cities).await?;
    Ok(cities)
}

/// Append a validated record, writing the proposed list before it becomes visible.
pub async fn append(
    store: &impl Store,
    list: &[SavedLocation],
    record: SavedLocation,
) -> Result<Vec<SavedLocation>, FlowError> {
    let mut next = list.to_vec();
    next.push(record);
    store.set(LOCATIONS_KEY, &next).await?;
    Ok(next)
}

/// Remove a record, writing the proposed list before it becomes visible.
pub async fn remove(
    store: &impl Store,
    list: &[SavedLocation],
    id: LocationId,
) -> Result<Vec<SavedLocation>, FlowError> {
    let next: Vec<SavedLocation> = list
        .iter()
        .filter(|saved| saved.id() != Some(id))
        .cloned()
        .collect();
    store.set(LOCATIONS_KEY, &next).await?;
    Ok(next)
}

/// Why a draft coordinate was rejected. Each variant has one localized message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordError {
    /// The field was blank.
    Blank,
    /// The text is not a number.
    NotNumeric,
    /// The parsed number is infinite or NaN.
    NotFinite,
    /// The value is outside the inclusive degree bound.
    OutOfRange,
}

/// Parse one draft field into a degree value rounded to four decimals.
///
/// `bound` is the inclusive absolute limit in ten-thousandths (900000 for
/// latitude, 1800000 for longitude). The draft stays text until this succeeds.
pub fn parse_coordinate(text: &str, bound: i32) -> Result<f64, CoordError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CoordError::Blank);
    }
    let value = match trimmed.parse::<f64>() {
        Ok(value) if value.is_finite() => value,
        Ok(_) => return Err(CoordError::NotFinite),
        Err(_) => return Err(CoordError::NotNumeric),
    };
    let rounded = LocationId::round4(value);
    // The cast saturates, so absurd inputs land in OutOfRange instead of wrapping.
    let ticks = (rounded * LocationId::SCALE as f64).round() as i64;
    if ticks.abs() > i64::from(bound) {
        return Err(CoordError::OutOfRange);
    }
    Ok(rounded)
}

/// The failure a test injects into a store operation.
#[cfg(test)]
#[derive(Clone, Copy)]
pub enum Fault {
    /// The host reports storage unavailable.
    Unavailable,
    /// The host reports the write quota exceeded.
    Quota,
}

/// An in-memory store for tests, with injectable read and write failures.
#[cfg(test)]
#[derive(Default)]
pub struct MemStore {
    values: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    reads: std::sync::Mutex<Option<Fault>>,
    writes: std::sync::Mutex<Option<Fault>>,
}

#[cfg(test)]
impl MemStore {
    /// Create an empty store that never fails.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fail subsequent reads with the given fault.
    pub fn fail_reads(&self, fault: Fault) {
        *self.reads.lock().unwrap() = Some(fault);
    }

    /// Fail subsequent writes with the given fault.
    pub fn fail_writes(&self, fault: Fault) {
        *self.writes.lock().unwrap() = Some(fault);
    }

    /// Read back one stored value as raw JSON text.
    pub fn raw(&self, key: &str) -> Option<String> {
        self.values.lock().unwrap().get(key).cloned()
    }

    /// Store raw JSON text, as if the host had accepted the write.
    pub fn put_raw(&self, key: &str, value: &str) {
        self.values.lock().unwrap().insert(key.into(), value.into());
    }
}

#[cfg(test)]
impl Store for MemStore {
    async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, StorageError> {
        if let Some(fault) = *self.reads.lock().unwrap() {
            return Err(fault.error());
        }
        match self.values.lock().unwrap().get(key) {
            Some(text) => serde_json::from_str(text).map(Some).map_err(StorageError::Decode),
            None => Ok(None),
        }
    }

    async fn set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<(), StorageError> {
        if let Some(fault) = *self.writes.lock().unwrap() {
            return Err(fault.error());
        }
        let text = serde_json::to_string(value).map_err(StorageError::Encode)?;
        self.values.lock().unwrap().insert(key.into(), text);
        Ok(())
    }

    async fn remove(&self, key: &str) -> Result<(), StorageError> {
        if let Some(fault) = *self.writes.lock().unwrap() {
            return Err(fault.error());
        }
        self.values.lock().unwrap().remove(key);
        Ok(())
    }
}

#[cfg(test)]
impl Fault {
    /// The host error this fault produces.
    fn error(self) -> StorageError {
        let request = match self {
            Self::Unavailable => tertium::RequestError::Unavailable,
            Self::Quota => tertium::RequestError::Quota,
        };
        StorageError::Request(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_format_and_parse_as_signed_ten_thousandths() {
        let seattle = LocationId::new(47.6062, -122.3321).unwrap();
        assert_eq!(seattle.as_segment(), "476062_-1223321");
        assert_eq!(LocationId::parse("476062_-1223321"), Some(seattle));
        assert_eq!(seattle.display(), "47.6062, -122.3321");
        // Whole degrees and trimmed zeros display without padding.
        let zero = LocationId::new(0.0, 0.0).unwrap();
        assert_eq!(zero.as_segment(), "0_0");
        assert_eq!(zero.display(), "0, 0");
    }

    #[test]
    fn ids_round_before_encoding_and_compare() {
        // Two spellings of the same rounded pair must compare equal.
        let a = LocationId::new(47.60624, -122.33206).unwrap();
        let b = LocationId::new(47.6062, -122.3321).unwrap();
        assert_eq!(a, b);
        // Rounding is half away from zero.
        assert_eq!(LocationId::round4(1.00005), 1.0001);
        assert_eq!(LocationId::round4(-1.00005), -1.0001);
        // Negative zero never displays.
        assert_eq!(LocationId::new(-0.00001, 0.0).unwrap().display(), "0, 0");
    }

    #[test]
    fn parse_rejects_malformed_and_out_of_range_segments() {
        for bad in [
            "", "abc", "476062", "476062_-1223321_", "_1", "47.6062_-122.3321",
            "+476062_0", "4760 62_0", "900001_0", "476062_-1800001", "910000_0",
            "476062_1800001", "--1_0", "1_-", "0x10_0",
        ] {
            assert_eq!(LocationId::parse(bad), None, "{bad} must be rejected");
        }
        // Inclusive bounds are valid.
        assert!(LocationId::parse("900000_-1800000").is_some());
        assert!(LocationId::parse("-900000_1800000").is_some());
    }

    #[test]
    fn range_checks_apply_before_encoding() {
        assert!(LocationId::new(90.0, -180.0).is_some());
        assert!(LocationId::new(-90.0, 180.0).is_some());
        assert!(LocationId::new(90.0001, 0.0).is_none());
        assert!(LocationId::new(0.0, 180.0001).is_none());
        assert!(LocationId::new(f64::NAN, 0.0).is_none());
        assert!(LocationId::new(0.0, f64::INFINITY).is_none());
    }

    #[test]
    fn languages_round_trip_through_storage_codes() {
        assert_eq!(Language::from_code("en"), Some(Language::English));
        assert_eq!(Language::from_code("es"), Some(Language::Spanish));
        assert_eq!(Language::from_code("de"), None);
        assert_eq!(Language::default(), Language::English);
        let json = serde_json::to_string(&Language::Spanish).unwrap();
        assert_eq!(json, "\"es\"");
    }

    #[test]
    fn themes_store_only_explicit_choices() {
        assert_eq!(serde_json::to_string(&StoredTheme::Dark).unwrap(), "\"dark\"");
        assert_eq!(StoredTheme::Light.flipped(), StoredTheme::Dark);
        assert_eq!(StoredTheme::Dark.theme_mode(), tertium::ThemeMode::Dark);
    }

    #[test]
    fn seed_records_are_valid_and_in_order() {
        let cities = seed();
        assert_eq!(cities.len(), 5);
        assert_eq!(cities[0].label.as_deref(), Some("Seattle"));
        assert_eq!(cities[4].label.as_deref(), Some("Miami"));
        for city in &cities {
            assert!(city.is_valid());
        }
    }

    #[test]
    fn records_show_label_plus_coordinates_or_just_coordinates() {
        let labeled = SavedLocation {
            label: Some("Office".into()),
            latitude: 47.6062,
            longitude: -122.3321,
        };
        assert_eq!(labeled.title(), "Office · 47.6062, -122.3321");
        let unlabeled = SavedLocation { label: None, latitude: 34.0522, longitude: -118.2437 };
        assert_eq!(unlabeled.title(), "34.0522, -118.2437");
        // A record with unusable coordinates is invalid, not silently zeroed.
        assert!(!SavedLocation { label: None, latitude: 91.0, longitude: 0.0 }.is_valid());
    }

    #[test]
    fn record_json_round_trips_and_omits_empty_labels() {
        let record = SavedLocation { label: None, latitude: 25.7617, longitude: -80.1918 };
        let json = serde_json::to_string(&record).unwrap();
        assert!(!json.contains("label"));
        let back: SavedLocation = serde_json::from_str(&json).unwrap();
        assert_eq!(back, record);
    }

    /// Run a flow to completion; MemStore futures never pend, so this is safe.
    fn run<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(future)
    }

    #[test]
    fn first_launch_seeds_only_when_the_key_is_absent() {
        let store = MemStore::new();
        // Absent key: seed the five cities in order and persist them.
        let seeded = run(load_or_seed(&store)).unwrap();
        assert_eq!(seeded.len(), 5);
        assert_eq!(seeded[0].label.as_deref(), Some("Seattle"));
        let stored: serde_json::Value =
            serde_json::from_str(&store.raw(LOCATIONS_KEY).unwrap()).unwrap();
        assert_eq!(stored.as_array().unwrap().len(), 5);
        // Present key: never re-seed, even after deletions.
        run(store.set(LOCATIONS_KEY, &seeded[..1])).unwrap();
        let kept = run(load_or_seed(&store)).unwrap();
        assert_eq!(kept.len(), 1);
        // An empty list is a valid stored state, not absence.
        run(store.set(LOCATIONS_KEY, &Vec::<SavedLocation>::new())).unwrap();
        assert_eq!(run(load_or_seed(&store)).unwrap().len(), 0);
    }

    #[test]
    fn failed_read_or_invalid_record_is_never_absence() {
        let store = MemStore::new();
        store.fail_reads(Fault::Unavailable);
        assert!(matches!(run(load_or_seed(&store)), Err(FlowError::Storage(_))));
        // A record with unusable coordinates fails initialization.
        *store.reads.lock().unwrap() = None;
        store.put_raw(LOCATIONS_KEY, r#"[{"latitude":91,"longitude":0}]"#);
        assert!(matches!(run(load_or_seed(&store)), Err(FlowError::InvalidRecord)));
        // A value that does not decode is a decode error, not absence.
        store.put_raw(LOCATIONS_KEY, "{not json");
        assert!(matches!(run(load_or_seed(&store)), Err(FlowError::Storage(StorageError::Decode(_)))));
    }

    #[test]
    fn writes_land_before_the_list_changes_and_failures_keep_the_old_list() {
        let store = MemStore::new();
        let first = SavedLocation { label: Some("A".into()), latitude: 1.0, longitude: 2.0 };
        let second = SavedLocation { label: None, latitude: 3.0, longitude: 4.0 };
        run(store.set(LOCATIONS_KEY, &[first.clone()])).unwrap();
        // A successful append returns the new list and stores it.
        let next = run(append(&store, &[first.clone()], second.clone())).unwrap();
        assert_eq!(next.len(), 2);
        let stored: Vec<SavedLocation> =
            serde_json::from_str(&store.raw(LOCATIONS_KEY).unwrap()).unwrap();
        assert_eq!(stored, next);
        // A failed write keeps the previous list and reports the failure.
        store.fail_writes(Fault::Quota);
        let failed = run(append(&store, &next, SavedLocation { label: None, latitude: 5.0, longitude: 6.0 }));
        assert!(matches!(failed, Err(FlowError::Storage(_))));
        let stored: Vec<SavedLocation> = serde_json::from_str(&store.raw(LOCATIONS_KEY).unwrap()).unwrap();
        assert_eq!(stored.len(), 2);
        // Removing a record writes the shortened list.
        *store.writes.lock().unwrap() = None;
        let removed = run(remove(&store, &next, second.id().unwrap())).unwrap();
        assert_eq!(removed, vec![first.clone()]);
        // Removing the last record writes an empty list, not a deleted key.
        let empty = run(remove(&store, &removed, first.id().unwrap())).unwrap();
        assert!(empty.is_empty());
        assert!(store.raw(LOCATIONS_KEY).is_some());
    }

    #[test]
    fn coordinate_drafts_reject_blank_nonnumeric_nonfinite_and_range_errors() {
        // Latitude bound 900000, longitude bound 1800000 in ten-thousandths.
        assert_eq!(parse_coordinate("", 900_000), Err(CoordError::Blank));
        assert_eq!(parse_coordinate("   ", 900_000), Err(CoordError::Blank));
        assert_eq!(parse_coordinate("abc", 900_000), Err(CoordError::NotNumeric));
        assert_eq!(parse_coordinate("1,5", 900_000), Err(CoordError::NotNumeric));
        assert_eq!(parse_coordinate("1e400", 900_000), Err(CoordError::NotFinite));
        assert_eq!(parse_coordinate("-1e400", 900_000), Err(CoordError::NotFinite));
        assert_eq!(parse_coordinate("90.0001", 900_000), Err(CoordError::OutOfRange));
        assert_eq!(parse_coordinate("-180.0001", 1_800_000), Err(CoordError::OutOfRange));
        // Inclusive bounds and rounding pass.
        assert_eq!(parse_coordinate("90", 900_000), Ok(90.0));
        assert_eq!(parse_coordinate("-180", 1_800_000), Ok(-180.0));
        assert_eq!(parse_coordinate("47.60624", 900_000), Ok(47.6062));
        // A minus sign and a decimal point both survive as text.
        assert_eq!(parse_coordinate("-122.3321", 1_800_000), Ok(-122.3321));
    }
}