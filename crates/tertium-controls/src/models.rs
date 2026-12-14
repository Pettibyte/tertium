//! Shared grid model and row events. Apps supply formatted display text.

use tertium::{PageModel, serde::Serialize};

/// Table or card collection, in display order.
#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub struct Grid {
    /// Accessible name of the collection.
    pub title: String,
    /// Columns in display order.
    pub fields: Vec<Field>,
    /// Records in display order.
    pub rows: Vec<Row>,
}

/// A column shared by all rows.
#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub struct Field {
    /// Key used by cells in this column.
    pub id: String,
    /// Localized column heading.
    pub label: String,
    /// Include this field in the compact card layout.
    pub summary: bool,
}

/// One grid record and its display values.
#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub struct Row {
    /// Stable key returned by row actions.
    pub id: String,
    /// Localized row heading.
    pub label: String,
    /// Display values keyed by column ID.
    pub cells: Vec<Cell>,
}

/// A formatted value in one grid column.
#[derive(Clone, PartialEq, PageModel, Serialize)]
#[serde(crate = "tertium::serde")]
pub struct Cell {
    /// Key of the corresponding field.
    pub field_id: String,
    /// Localized value.
    pub text: String,
}

/// Context sent to the selected grid action.
#[derive(PageModel)]
pub struct RowEvent {
    /// Stable key of the selected record.
    pub row_id: String,
}
