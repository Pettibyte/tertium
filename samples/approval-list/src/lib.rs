//! App-owned demo records, session state, and saved-route lookup.

use tertium::{Lifecycle, Route, StartupContext};

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

pub(crate) const SAVED_ROUTE_KEY: &str = "approval-start-page";

/// Sign-in and foreground reminders belong to one open session.
#[derive(Default)]
pub struct App {
    signed_in: bool,
    refresh_due: bool,
    status_language: Language,
}

/// The demo translates only the list's loading and result messages.
#[derive(Default, Clone, Copy)]
enum Language {
    #[default]
    English,
    German,
}

/// The CLI supplies all catalogs this sample needs.
pub fn catalogs() -> Vec<serde_json::Value> {
    vec![]
}

/// Look up the same fixture records for list labels and access checks.
pub(crate) fn request_title(id: &str) -> Option<&'static str> {
    match id {
        "laptop-42" => Some("Approve laptop purchase"),
        "travel-17" => Some("Approve travel request"),
        "supplies-09" => Some("Approve office supplies"),
        _ => None,
    }
}

/// Restore only a route that the app saved, not sign-in state or drafts.
async fn startup(ctx: StartupContext<App>) -> Option<Route> {
    let path = ctx
        .system()
        .storage()
        .get::<String>(SAVED_ROUTE_KEY)
        .await
        .ok()??;
    routes::TABLE.match_path(&path)
}

/// Let the list offer a refresh without resubmitting a live filter.
fn lifecycle(app: &mut App, event: Lifecycle) {
    if matches!(event, Lifecycle::Foregrounded) {
        app.refresh_due = true;
    }
}
