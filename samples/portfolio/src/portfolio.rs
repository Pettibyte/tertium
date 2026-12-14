//! Raw holdings and daily values. Convert them to display values only at the view boundary.

use crate::{controls::Point, locale::Locale};
use tertium::{PageModel, serde::Serialize};
use tertium_controls::{Cell, Field, Grid, Row};

pub(crate) struct Holding {
    pub id: &'static str,
    pub name: &'static str,
    pub units: u32,
    pub cents: u32,
}

pub(crate) const HOLDINGS: &[Holding] = &[
    Holding {
        id: "northwind-index",
        name: "Northwind Index",
        units: 1234,
        cents: 8450625,
    },
    Holding {
        id: "harbor-bonds",
        name: "Harbor Bonds",
        units: 275,
        cents: 2734890,
    },
];

/// Use the same column name on the grid and the detail page.

pub(crate) fn units_label(locale: Locale) -> &'static str {
    locale.text("Units", "Anteile")
}

/// Name the market value on both pages.
pub(crate) fn value_label(locale: Locale) -> &'static str {
    locale.text("Market value", "Marktwert")
}

/// Format visible holdings for the shared data grid.
pub(crate) fn grid(locale: Locale, hidden: &[String]) -> Grid {
    let fields = [
        ("units", units_label(locale), false),
        ("value", value_label(locale), true),
    ]
    .map(|(id, label, summary)| Field {
        id: id.into(),
        label: label.into(),
        summary,
    });
    let rows = HOLDINGS
        .iter()
        .filter(|holding| !hidden.iter().any(|id| id == holding.id))
        .map(|holding| Row {
            id: holding.id.into(),
            label: holding.name.into(),
            cells: [
                ("units", locale.number(holding.units)),
                ("value", locale.usd(holding.cents)),
            ]
            .map(|(field_id, text)| Cell {
                field_id: field_id.into(),
                text,
            })
            .into(),
        })
        .collect();
    Grid {
        title: locale.text("Holdings", "Bestände").into(),
        fields: fields.into(),
        rows,
    }
}

// January 2025 fixture: day of the month and portfolio value in USD cents.
const SERIES: &[(u8, u32)] = &[
    (2, 10245000),
    (7, 10480025),
    (12, 10332950),
    (18, 10773315),
    (25, 11185515),
];

#[derive(Clone, Copy, Default)]
pub(crate) enum Range {
    #[default]
    January,
    JanuaryLate,
    February,
}

impl Range {
    /// Select the fixture slice without copying the series.
    fn values(self) -> &'static [(u8, u32)] {
        match self {
            Self::January => SERIES,
            Self::JanuaryLate => &SERIES[2..],
            Self::February => &[],
        }
    }
}

#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub(crate) struct Reading {
    label: String,
}

#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub(crate) struct Performance {
    points: Vec<Point>,
    rows: Vec<Reading>,
    summary: String,
}

/// Derive the plot and accessible readings from the same observations.
pub(crate) fn performance(locale: Locale, range: Range) -> Performance {
    let values = range.values();
    let points = values
        .iter()
        .map(|&(day, cents)| Point {
            x: day.into(),
            y: f64::from(cents) / 100.0,
        })
        .collect();
    let date = |day| locale.date(2025, 1, day);
    let rows = values
        .iter()
        .map(|&(day, cents)| Reading {
            label: format!("{}: {}", date(day), locale.usd(cents)),
        })
        .collect();
    let summary = match values.last() {
        Some(&(day, cents)) => {
            let count = locale.number(values.len() as u32);
            let last = date(day);
            let value = locale.usd(cents);
            match locale {
                Locale::English => {
                    format!("{count} observations. Closing value on {last}: {value}")
                }
                Locale::German => format!("{count} Messwerte. Schlusswert am {last}: {value}"),
            }
        }
        None => locale
            .text(
                "No observations in this range.",
                "Keine Messwerte in diesem Zeitraum.",
            )
            .into(),
    };
    Performance {
        points,
        rows,
        summary,
    }
}
