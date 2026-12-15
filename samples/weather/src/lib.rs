//! Weather sample app root: shared session state, startup initialization, and page wiring.
//!
//! The session owns one `App` per launch. Pages read it through `ctx.app` and
//! change it through `ctx.app_mut`; drafts and validation errors stay on pages.

mod cache;
mod labels;
mod nws;
mod store;
mod time;
mod weather;
// The offline test seams compile only into the lib's own test builds.
#[cfg(test)]
mod test_harness;
#[cfg(test)]
mod test_server;

use tertium::StartupContext;

/// Outcome of reading the saved-location list at startup.
///
/// A failed read or an invalid record is a failure, never an empty list: the
/// Home page offers Retry and blocks mutations until initialization succeeds.
/// A valid deep link still loads weather in this state.
#[derive(Default)]
pub enum Init {
    /// The list could not be read; mutations are blocked until Retry succeeds.
    #[default]
    Failed,
    /// The list is ready for display and mutation.
    Ready(Vec<store::SavedLocation>),
}

/// State shared across routes for one session.
pub struct App {
    /// The display language. English until the user selects explicitly.
    pub language: store::Language,
    /// The explicit appearance choice. `None` follows the platform.
    pub theme: Option<store::StoredTheme>,
    /// The saved-location initialization outcome.
    pub init: Init,
    /// True while a Save or Delete write is in flight. Overlapping writes are
    /// prevented by ignoring new mutations until the write completes.
    pub write_busy: bool,
    /// Cached reports for unsaved deep-link locations, in session memory only.
    /// Saved locations cache under `store::report_key` instead.
    pub reports: weather::SessionReports,
}

impl Default for App {
    fn default() -> Self {
        Self {
            language: store::Language::default(),
            theme: None,
            // Conservative until the initializer proves the list readable.
            init: Init::default(),
            write_busy: false,
            reports: weather::SessionReports::default(),
        }
    }
}

impl App {
    /// Resolve a link against the saved list without adding it or exposing storage policy to the page.
    fn location(
        &self,
        id: store::LocationId,
        storage: tertium::Storage,
    ) -> (String, weather::Destination) {
        if let Init::Ready(list) = &self.init {
            if let Some(record) = list.iter().find(|record| record.id() == Some(id)) {
                return (record.title(), weather::Destination::Saved(storage));
            }
        }
        (
            id.display(),
            weather::Destination::Unsaved(self.reports.clone()),
        )
    }
}

/// The sample adds no control packages; the CLI always includes the standard
/// Tertium controls (VisibilityContainer, DataGrid, Sheet).
pub fn catalogs() -> Vec<serde_json::Value> {
    vec![]
}

/// Restore both preferences and initialize saved locations before any route
/// resolves. Presentation is set before the first mount so a deep link never
/// flashes the wrong language or theme. A storage failure here sets the failed
/// state but must not block the Location page's weather pipeline.
pub async fn initialize(ctx: StartupContext<App>) {
    let storage = ctx.system().storage();
    // Language first: every later surface builds its labels from this choice.
    let language = storage
        .get::<String>(store::LANGUAGE_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|code| store::Language::from_code(&code))
        .unwrap_or_default();
    ctx.set_language_tag(language.code());
    // The drawer follows the restored language before the first mount.
    ctx.set_drawer_labels(labels::drawer(language));
    ctx.app_mut(|app| app.language = language);
    // An absent or unreadable theme leaves the session in System mode.
    if let Ok(Some(theme)) = storage.get::<store::StoredTheme>(store::THEME_KEY).await {
        ctx.set_theme_mode(theme.theme_mode());
        ctx.app_mut(|app| app.theme = Some(theme));
    }
    // Seed only when the key is absent; a failed read or invalid record fails.
    let storage = store::HostStore(&storage);
    let init = match store::load_or_seed(&storage).await {
        Ok(list) => Init::Ready(list),
        Err(_) => Init::Failed,
    };
    ctx.app_mut(|app| app.init = init);
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));
