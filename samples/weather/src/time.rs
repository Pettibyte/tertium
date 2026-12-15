//! Civil-date arithmetic from NWS offsets, without a time-zone database.
//!
//! NWS timestamps carry the location's numeric offset, which encodes its zone.
//! The device time zone never enters a heading or an observation time.

use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    /// The browser has no system clock; JS supplies the instant in milliseconds.
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn date_now() -> f64;
}

/// An ISO-8601 timestamp with a numeric offset, split into civil parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timestamp {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    /// Offset from UTC in minutes, e.g. -480 for a winter US Pacific zone.
    pub offset_minutes: i32,
}

impl Timestamp {
    /// Parse `2026-12-14T19:00:00-08:00` or a `Z` suffix. Malformed text is
    /// rejected rather than guessed.
    pub fn parse(text: &str) -> Option<Self> {
        let (date, rest) = text.split_once('T')?;
        let (year, month, day) = split_digits(date, '-', 3)?;
        // The offset is a trailing "Z", a signed "±HH:MM", or absent.
        let (time, offset) = if let Some(time) = rest.strip_suffix('Z') {
            (time, Some("Z"))
        } else if rest.len() > 6
            && matches!(rest.as_bytes()[rest.len() - 6], b'-' | b'+')
            && rest.as_bytes()[rest.len() - 3] == b':'
        {
            (&rest[..rest.len() - 6], Some(&rest[rest.len() - 6..]))
        } else {
            (rest, None)
        };
        let (hour, minute, _second) = split_digits(time, ':', 3)?;
        let offset_minutes = match offset {
            Some("Z") | Some("+00:00") => 0,
            Some(text) => {
                let (sign, body) = match text.as_bytes()[0] {
                    b'-' => (-1, &text[1..]),
                    b'+' => (1, &text[1..]),
                    _ => return None,
                };
                let parts = split_parts(body, ':', 2)?;
                let hours = parse_u32(parts[0])?;
                let minutes = parse_u32(parts[1])?;
                if minutes > 59 || hours > 23 {
                    return None;
                }
                sign * (hours as i32 * 60 + minutes as i32)
            }
            // A timestamp without an offset cannot place a civil date.
            None => return None,
        };
        Some(Self {
            year: parse_i32(year)?,
            month: parse_u32(month)?,
            day: parse_u32(day)?,
            hour: parse_u32(hour)?,
            minute: parse_u32(minute)?,
            offset_minutes,
        })
    }

    /// The UTC instant in epoch seconds.
    pub fn epoch(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * 86_400
            + self.hour as i64 * 3_600
            + self.minute as i64 * 60
            - i64::from(self.offset_minutes) * 60
    }

    /// The civil date written in the timestamp, at the location's own zone.
    pub fn civil_date(&self) -> (i32, u32, u32) {
        (self.year, self.month, self.day)
    }

    /// The local wall-clock time as `HH:MM`.
    pub fn hhmm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// Split `text` on `separator` into exactly `count` non-empty groups.
fn split_parts(text: &str, separator: char, count: usize) -> Option<Vec<&str>> {
    let parts: Vec<&str> = text.split(separator).collect();
    (parts.len() == count && parts.iter().all(|part| !part.is_empty())).then_some(parts)
}

/// Split into exactly `count` groups and return the first three.
fn split_digits(text: &str, separator: char, count: usize) -> Option<(&str, &str, &str)> {
    let parts = split_parts(text, separator, count)?;
    Some((parts[0], parts[1], parts.get(2).copied().unwrap_or("")))
}

fn parse_u32(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn parse_i32(text: &str) -> Option<i32> {
    text.parse().ok()
}

/// The current instant in epoch seconds.
///
/// The browser target reads `Date.now()` through JS; native targets use the
/// system time. Both return seconds since the Unix epoch.
pub fn now_epoch() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        (date_now() / 1000.0) as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or_default()
    }
}

/// Days from 1970-01-01 to a civil date (Hinnant's algorithm).
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = div_euclid(year, 400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5
        + i64::from(day)
        - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The civil date from days since 1970-01-01.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let shifted = days + 719_468;
    let era = div_euclid(shifted, 146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month =
        (if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 }) as u32;
    ((if month <= 2 { year + 1 } else { year }) as i32, month, day)
}

/// Euclidean division, so negative day counts still floor toward past dates.
fn div_euclid(value: i64, divisor: i64) -> i64 {
    let quotient = value / divisor;
    let remainder = value % divisor;
    if remainder != 0 && (remainder < 0) != (divisor < 0) {
        quotient - 1
    } else {
        quotient
    }
}

/// Whole days between two civil dates, second minus first.
pub fn days_between(first: (i32, u32, u32), second: (i32, u32, u32)) -> i64 {
    let first = days_from_civil(first.0, first.1, first.2);
    let second = days_from_civil(second.0, second.1, second.2);
    second - first
}

/// The location's civil date for an instant, using the location's offset.
/// The device time zone never enters.
pub fn civil_at(epoch: i64, offset_minutes: i32) -> (i32, u32, u32) {
    let local = epoch + i64::from(offset_minutes) * 60;
    civil_from_days(local.div_euclid(86_400))
}

/// A weekday index with Sunday as 0, matching the label tables.
pub fn weekday(date: (i32, u32, u32)) -> usize {
    // 1970-01-01 was a Thursday, so day 0 maps to index 4.
    let days = days_from_civil(date.0, date.1, date.2);
    ((days + 4).rem_euclid(7)) as usize
}

/// The heading kind for one forecast period, derived without a time-zone
/// database. `today` is the location's civil date for `now_epoch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heading {
    /// The location's current day, daytime period.
    Today,
    /// The location's current night.
    Tonight,
    /// The next day, daytime period.
    Tomorrow,
    /// The next night.
    TomorrowNight,
    /// A later day's daytime period.
    WeekdayDay(usize),
    /// A later day's night period.
    WeekdayNight(usize),
}

/// Derive the heading from the period start, its daytime flag, and the
/// location's civil date. Returns `None` for a malformed start, so the caller
/// can fall back to the NWS period name.
pub fn heading(start: &Timestamp, is_daytime: bool, today: (i32, u32, u32)) -> Option<Heading> {
    let delta = days_between(today, start.civil_date());
    Some(match delta {
        0 if is_daytime => Heading::Today,
        0 => Heading::Tonight,
        1 if is_daytime => Heading::Tomorrow,
        1 => Heading::TomorrowNight,
        _ if is_daytime => Heading::WeekdayDay(weekday(start.civil_date())),
        _ => Heading::WeekdayNight(weekday(start.civil_date())),
    })
}

/// Format the observation time from its own offset: `14:20 UTC` when the
/// offset is zero, otherwise the wall-clock time and the numeric offset.
pub fn format_observed(timestamp: &Timestamp) -> String {
    let zone = if timestamp.offset_minutes == 0 {
        "UTC".to_owned()
    } else {
        let sign = if timestamp.offset_minutes < 0 { '-' } else { '+' };
        let minutes = timestamp.offset_minutes.unsigned_abs();
        format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    };
    format!("{} {zone}", timestamp.hhmm())
}

/// Format an epoch second as a UTC `HH:MM`, for the cache's last-update mark.
pub fn format_utc_hhmm(epoch: i64) -> String {
    let second = epoch.rem_euclid(86_400);
    format!("{:02}:{:02}", second / 3_600, (second % 3_600) / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_parse_offsets_and_convert_to_instants() {
        let pacific = Timestamp::parse("2026-12-14T19:00:00-08:00").unwrap();
        assert_eq!(pacific.civil_date(), (2026, 12, 14));
        assert_eq!(pacific.offset_minutes, -480);
        // 19:00 at -08:00 is 03:00 UTC the next day.
        assert_eq!(pacific.epoch(), days_from_civil(2026, 12, 15) * 86_400 + 3 * 3_600);
        let utc = Timestamp::parse("2026-12-14T16:00:00+00:00").unwrap();
        assert_eq!(utc.offset_minutes, 0);
        assert_eq!(format_observed(&utc), "16:00 UTC");
        assert_eq!(format_observed(&pacific), "19:00 -08:00");
        // Malformed text is rejected rather than guessed.
        assert!(Timestamp::parse("2026-12-14").is_none());
        assert!(Timestamp::parse("2026-12-14T19:00:00").is_none());
        assert!(Timestamp::parse("not a date").is_none());
    }

    #[test]
    fn civil_dates_use_the_location_offset_not_the_device() {
        // 2026-12-15T02:00Z is still 2026-12-14 at a -08:00 location.
        let epoch = Timestamp::parse("2026-12-15T02:00:00Z").unwrap().epoch();
        assert_eq!(civil_at(epoch, -480), (2026, 12, 14));
        assert_eq!(civil_at(epoch, 0), (2026, 12, 15));
        // The epoch round-trips through civil dates.
        let date = (2026, 12, 14);
        let epoch = days_from_civil(date.0, date.1, date.2) * 86_400 + 43_200;
        assert_eq!(civil_at(epoch, 0), date);
        assert_eq!(days_between((2026, 12, 14), (2026, 12, 15)), 1);
        assert_eq!(days_between((2026, 12, 15), (2026, 12, 14)), -1);
    }

    #[test]
    fn weekday_matches_known_dates() {
        // 1970-01-01 was a Thursday.
        assert_eq!(weekday((1970, 1, 1)), 4);
        // 2026-12-14 is a Monday.
        assert_eq!(weekday((2026, 12, 14)), 1);
    }

    #[test]
    fn headings_derive_from_the_location_date() {
        let today = (2026, 12, 14);
        let day = Timestamp::parse("2026-12-14T15:00:00-08:00").unwrap();
        let night = Timestamp::parse("2026-12-14T19:00:00-08:00").unwrap();
        assert_eq!(heading(&day, true, today), Some(Heading::Today));
        assert_eq!(heading(&night, false, today), Some(Heading::Tonight));
        let tomorrow = Timestamp::parse("2026-12-15T07:00:00-08:00").unwrap();
        assert_eq!(heading(&tomorrow, true, today), Some(Heading::Tomorrow));
        let tomorrow_night = Timestamp::parse("2026-12-15T19:00:00-08:00").unwrap();
        assert_eq!(heading(&tomorrow_night, false, today), Some(Heading::TomorrowNight));
        let later = Timestamp::parse("2026-12-17T07:00:00-08:00").unwrap();
        // 2026-12-17 is a Thursday.
        assert_eq!(heading(&later, true, today), Some(Heading::WeekdayDay(4)));
        // The cross-date case: 2026-12-15T02:00Z is still Dec 14 at a
        // -08:00 location, so its night is "Tonight" even though the
        // device's UTC calendar already says Dec 15.
        let device_epoch = Timestamp::parse("2026-12-15T02:00:00Z").unwrap().epoch();
        let location_today = civil_at(device_epoch, -480);
        assert_eq!(location_today, (2026, 12, 14));
        assert_eq!(heading(&night, false, location_today), Some(Heading::Tonight));
        assert!(Timestamp::parse("bad").is_none());
    }

    #[test]
    fn utc_marks_format_without_a_zone_database() {
        // 16:00 UTC on any day.
        let epoch = days_from_civil(2026, 12, 14) * 86_400 + 16 * 3_600;
        assert_eq!(format_utc_hhmm(epoch), "16:00");
    }
}