//! Independent catalog for the generated-app tests. Neither host knows its name.

use tertium::PageModel;
use tertium_controls::{Binding, Control, NamedAction};

#[allow(dead_code)]
#[derive(PageModel)]
struct Rated {
    value: f64,
}

#[allow(dead_code)]
#[derive(Control)]
#[control(web = "rating.tsx", ios = "Rating.swift", macos = "Rating.swift")]
struct Rating {
    value: Binding<f64>,
    actions: Vec<NamedAction<Rated>>,
}

tertium_controls::catalog!("https://example.org/rating/catalog.json", [Rating]);
