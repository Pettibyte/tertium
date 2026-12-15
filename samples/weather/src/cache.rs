//! The persistent weather cache: one entry per location, per-section freshness.
//!
//! The cache stores the original NWS values the cards render, including icon
//! URLs, timestamps, and the location time zone. Translated strings and image
//! bytes are never stored here. Unsaved deep links keep the same shape in
//! session memory only.

use crate::nws::{Forecast, Observation};
use tertium::serde::{Deserialize, Serialize};

/// One cached section: the original values plus fetch bookkeeping.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct Section<T> {
    /// When the section was fetched, in epoch seconds.
    pub fetched_at: i64,
    /// When the section expires, or `None` when NWS sent no freshness header.
    /// A section without expiry is stale on the next visit.
    pub expires_at: Option<i64>,
    /// The original NWS values the cards render.
    pub data: T,
}

impl<T> Section<T> {
    /// True when the section has no data or is expired at `now`.
    pub fn expired(&self, now: i64) -> bool {
        self.expires_at.is_none_or(|expires| expires <= now)
    }
}

/// The cached report for one location.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(crate = "tertium::serde")]
pub struct CachedReport {
    /// Location time zone from the points response.
    pub time_zone: String,
    /// Forecast URL, kept so refreshing needs no second points request.
    pub forecast_url: Option<String>,
    /// Stations URL, kept for the same reason.
    pub stations_url: Option<String>,
    /// The latest observation, when one was fetched.
    pub observation: Option<Section<Observation>>,
    /// The day/night forecast, when one was fetched.
    pub forecast: Option<Section<Forecast>>,
}

impl CachedReport {
    /// True when a section is missing or expired at `now`.
    pub fn section_expired<T>(&self, section: &Option<Section<T>>, now: i64) -> bool {
        section.as_ref().is_none_or(|section| section.expired(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation() -> Observation {
        Observation {
            station: "KSEA".into(),
            timestamp: "2026-12-14T16:00:00+00:00".into(),
            text_description: "Mostly cloudy".into(),
            icon: "https://api.weather.gov/icons/x".into(),
            ..Observation::default()
        }
    }

    #[test]
    fn sections_expire_on_clock_and_without_freshness() {
        let fresh = Section { fetched_at: 100, expires_at: Some(200), data: observation() };
        assert!(!fresh.expired(150));
        // Expiry is inclusive: a section at its expiry is no longer fresh.
        assert!(fresh.expired(200));
        // No freshness header means stale on the next visit.
        let unknown = Section { fetched_at: 100, expires_at: None, data: observation() };
        assert!(unknown.expired(101));
    }

    #[test]
    fn reports_track_each_section_independently() {
        let report = CachedReport {
            time_zone: "America/Los_Angeles".into(),
            forecast_url: Some("https://api.weather.gov/f".into()),
            stations_url: Some("https://api.weather.gov/s".into()),
            observation: Some(Section {
                fetched_at: 100,
                expires_at: Some(200),
                data: observation(),
            }),
            forecast: None,
        };
        // Only the missing forecast needs a request.
        assert!(report.section_expired(&report.forecast, 150));
        assert!(!report.section_expired(&report.observation, 150));
        // Both expired.
        assert!(report.section_expired(&report.observation, 200));
    }

    #[test]
    fn cache_round_trips_through_storage_json() {
        let report = CachedReport {
            time_zone: "America/New_York".into(),
            forecast_url: None,
            stations_url: Some("https://api.weather.gov/s".into()),
            observation: Some(Section {
                fetched_at: 1_765_718_400,
                expires_at: Some(1_765_718_700),
                data: observation(),
            }),
            forecast: None,
        };
        let json = serde_json::to_string(&report).unwrap();
        // Translated strings and image bytes never enter the cache.
        assert!(!json.contains("Mayormente"));
        let back: CachedReport = serde_json::from_str(&json).unwrap();
        assert_eq!(back, report);
    }
}