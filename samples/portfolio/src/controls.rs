//! Declare the portfolio's read-only plot and its Web and iOS implementations.

use tertium::{PageModel, serde::Serialize};
use tertium_controls::{Binding, Control};

/// One sample on the performance plot.
#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub(crate) struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

#[allow(dead_code)]
#[derive(Control)]
#[control(
    web = "controls/performance-plot.tsx",
    ios = "controls/PerformancePlot.swift"
)]
struct PerformancePlot {
    points: Binding<Vec<Point>>,
}

tertium_controls::catalog!(
    "https://example.org/portfolio/catalog.json",
    [PerformancePlot]
);
