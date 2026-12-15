//! Home page: the saved-location picker, the add-location sheet, and the
//! failed-initialization state. No weather request happens on this page.

use crate::{
    Init,
    labels::{self, HomeLabels},
    routes,
    store::{self, CoordError, HostStore, Language, LocationId, SavedLocation, Store},
};
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App>;

/// One picker row: the stable ID plus localized display strings.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct HomeRow {
    /// The deep-link segment; row actions bind to it, never to the list index.
    id: String,
    /// "Label · coords" or just coords, independent of language.
    title: String,
    /// The Delete button's accessible name, e.g. "Delete Seattle".
    delete_label: String,
}

/// The visible model. Drafts live in the renderer until an action reads them.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    /// Every Home string in the active language.
    labels: HomeLabels,
    /// The picker rows in entry order.
    locations: Vec<HomeRow>,
    /// Show "Add a location to see its weather." when the list is empty.
    show_empty: bool,
    /// Show Retry while initialization failed.
    show_failed: bool,
    /// The outer explanation, e.g. a Delete that did not save.
    status: String,
    /// The add sheet is presenting.
    sheet_open: bool,
    /// False while a write is pending; the sheet refuses dismissal then.
    sheet_dismissible: bool,
    /// The in-sheet explanation, e.g. a Save that did not save.
    sheet_status: String,
    /// The optional label draft, kept as text.
    label_draft: String,
    /// The latitude draft, kept as text.
    latitude_draft: String,
    /// The longitude draft, kept as text.
    longitude_draft: String,
    /// The localized latitude error, empty when valid.
    latitude_error: String,
    /// The localized longitude error, empty when valid.
    longitude_error: String,
}

impl Default for Model {
    /// Seed the first view in English before `load` reads the session.
    fn default() -> Self {
        Self {
            labels: labels::home(Language::default()),
            locations: Vec::new(),
            show_empty: false,
            show_failed: false,
            status: String::new(),
            sheet_open: false,
            sheet_dismissible: true,
            sheet_status: String::new(),
            label_draft: String::new(),
            latitude_draft: String::new(),
            longitude_draft: String::new(),
            latitude_error: String::new(),
            longitude_error: String::new(),
        }
    }
}

/// Build one picker row in the active language.
fn row(saved: &SavedLocation, language: Language) -> HomeRow {
    let title = saved.title();
    // The accessible name is built before the title moves into the row.
    let delete_label = labels::delete_name(language, &title);
    HomeRow {
        // Records reaching this page are valid; an unusable ID stays inert.
        id: saved.id().map_or_else(String::new, |id| id.as_segment()),
        title,
        delete_label,
    }
}

/// True when the list is ready and no write is in flight.
fn ready_and_idle(ctx: &Ctx) -> bool {
    ctx.app(|app| matches!(app.init, Init::Ready(_)) && !app.write_busy)
}

/// The current saved list, or empty when initialization failed.
fn current_list(ctx: &Ctx) -> Vec<SavedLocation> {
    ctx.app(|app| match &app.init {
        Init::Ready(list) => list.clone(),
        Init::Failed => Vec::new(),
    })
}

/// Render the picker, the empty notice, or the failed state from session state.
fn render(ctx: &Ctx, language: Language) {
    let list = ctx.app(|app| match &app.init {
        Init::Ready(list) => Some(list.clone()),
        Init::Failed => None,
    });
    let labels = labels::home(language);
    ctx.update(|m| {
        m.labels = labels;
        match list {
            Some(list) => {
                m.locations = list.iter().map(|saved| row(saved, language)).collect();
                m.show_empty = list.is_empty();
                m.show_failed = false;
            }
            None => {
                m.locations.clear();
                m.show_empty = false;
                m.show_failed = true;
            }
        }
    });
}

/// Discard the draft and close the sheet unless a write is pending.
fn discard(ctx: &Ctx) {
    if ctx.app(|app| app.write_busy) {
        return;
    }
    ctx.update(|m| {
        m.sheet_open = false;
        m.sheet_dismissible = true;
        m.label_draft.clear();
        m.latitude_draft.clear();
        m.longitude_draft.clear();
        m.latitude_error.clear();
        m.longitude_error.clear();
        m.sheet_status.clear();
    });
}

/// Map one draft coordinate error to its localized message.
fn coord_message(error: Result<(), CoordError>, labels: &HomeLabels, range: &str) -> String {
    match error {
        Ok(()) => String::new(),
        Err(CoordError::Blank) => labels.error_blank.clone(),
        Err(CoordError::NotNumeric) => labels.error_numeric.clone(),
        Err(CoordError::NotFinite) => labels.error_finite.clone(),
        Err(CoordError::OutOfRange) => range.to_owned(),
    }
}

/// Trim the optional label; blank text stores no label.
fn trimmed_label(label: &str) -> Option<String> {
    let trimmed = label.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

struct Home;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl Home {
    /// Render the picker from the session state in the active language.
    async fn load(ctx: Ctx) {
        let language = ctx.app(|app| app.language);
        ctx.set_language_tag(language.code());
        render(&ctx, language);
    }

    /// Open the add sheet only when the list is ready and no write is pending.
    ///
    /// The renderer keeps TextField drafts in the surface data model, where
    /// they outlive the sheet's unmount, and the Rust model never sees them.
    /// The button's context supplies the live draft so the sheet can adopt it
    /// into the model and then clear it; the clear is the only change that can
    /// reset the data model. Adopt and clear must be separate turns: one turn
    /// coalesces them into no net change, and no patch would reach the host.
    async fn open_sheet(ctx: Ctx, label: String, latitude: String, longitude: String) {
        if !ready_and_idle(&ctx) {
            return;
        }
        ctx.update(|m| {
            m.label_draft = label;
            m.latitude_draft = latitude;
            m.longitude_draft = longitude;
        });
        // A separate turn makes the reset below a real model change.
        let _ = ctx.delay(0).await;
        ctx.update(|m| {
            m.label_draft.clear();
            m.latitude_draft.clear();
            m.longitude_draft.clear();
            m.latitude_error.clear();
            m.longitude_error.clear();
            m.sheet_status.clear();
            m.sheet_open = true;
            m.sheet_dismissible = true;
        });
    }

    /// Cancel discards the draft; a pending write keeps the sheet locked.
    async fn close_sheet(ctx: Ctx) {
        discard(&ctx);
    }

    /// Platform dismissal follows the same rule as Cancel.
    async fn dismiss_sheet(ctx: Ctx) {
        discard(&ctx);
    }

    /// Validate the draft, write the proposed list, and close the sheet only
    /// after the storage write confirms. Errors keep the draft open.
    async fn save_location(ctx: Ctx, label: String, latitude: String, longitude: String) {
        if !ready_and_idle(&ctx) {
            return;
        }
        let language = ctx.app(|app| app.language);
        let labels = labels::home(language);
        let existing = current_list(&ctx);
        // Validate each coordinate independently; the draft stays text.
        let lat = LocationId::parse_latitude(&latitude);
        let lon = LocationId::parse_longitude(&longitude);
        if lat.is_err() || lon.is_err() {
            let lat_error =
                coord_message(lat.map(|_| ()), &labels, &labels.error_latitude);
            let lon_error =
                coord_message(lon.map(|_| ()), &labels, &labels.error_longitude);
            ctx.update(|m| {
                m.latitude_error = lat_error;
                m.longitude_error = lon_error;
                m.sheet_status.clear();
            });
            return;
        }
        let record = SavedLocation {
            label: trimmed_label(&label),
            latitude: lat.unwrap(),
            longitude: lon.unwrap(),
        };
        // A duplicate rounded pair is rejected without touching the list.
        if existing.iter().any(|saved| saved.id() == record.id()) {
            ctx.update(|m| {
                m.latitude_error.clear();
                m.longitude_error.clear();
                m.sheet_status = labels.error_duplicate.clone();
            });
            return;
        }
        // Write the proposed list before the displayed rows change.
        ctx.app_mut(|app| app.write_busy = true);
        ctx.update(|m| m.sheet_dismissible = false);
        let store = HostStore(&ctx.system().storage());
        let result = store::append(&store, &existing, record).await;
        ctx.app_mut(|app| app.write_busy = false);
        match result {
            Ok(next) => {
                ctx.app_mut(|app| app.init = Init::Ready(next.clone()));
                ctx.update(|m| {
                    m.locations = next.iter().map(|saved| row(saved, language)).collect();
                    m.show_empty = false;
                    m.show_failed = false;
                    m.sheet_open = false;
                    m.sheet_dismissible = true;
                    m.status.clear();
                    m.sheet_status.clear();
                    m.label_draft.clear();
                    m.latitude_draft.clear();
                    m.longitude_draft.clear();
                    m.latitude_error.clear();
                    m.longitude_error.clear();
                });
            }
            // Keep the previous list and explain that the change did not save.
            Err(_) => {
                ctx.update(|m| {
                    m.sheet_dismissible = true;
                    m.sheet_status = labels.save_failed.clone();
                });
            }
        }
    }

    /// Delete a record, then drop its cached report on a best-effort basis.
    async fn delete_location(ctx: Ctx, id: String) {
        if !ready_and_idle(&ctx) {
            return;
        }
        // Row IDs come from our own formatting; ignore anything else.
        let Some(id) = LocationId::parse(&id) else { return };
        let language = ctx.app(|app| app.language);
        let existing = current_list(&ctx);
        ctx.app_mut(|app| app.write_busy = true);
        let store = HostStore(&ctx.system().storage());
        let result = store::remove(&store, &existing, id).await;
        ctx.app_mut(|app| app.write_busy = false);
        match result {
            Ok(next) => {
                ctx.app_mut(|app| app.init = Init::Ready(next.clone()));
                // Removing the record removes its cached report.
                let _ = store.remove(&store::report_key(&id)).await;
                ctx.update(|m| {
                    m.locations = next.iter().map(|saved| row(saved, language)).collect();
                    m.show_empty = next.is_empty();
                    m.status.clear();
                });
            }
            Err(_) => {
                ctx.update(|m| m.status = labels::home(language).save_failed);
            }
        }
    }

    /// Retry the saved-list read after a failed initialization.
    async fn retry_init(ctx: Ctx) {
        let language = ctx.app(|app| app.language);
        let store = HostStore(&ctx.system().storage());
        match store::load_or_seed(&store).await {
            Ok(list) => {
                ctx.app_mut(|app| app.init = Init::Ready(list.clone()));
                ctx.update(|m| {
                    m.show_failed = false;
                    m.show_empty = list.is_empty();
                    m.locations = list.iter().map(|saved| row(saved, language)).collect();
                });
            }
            // The failed state stays visible; Retry remains available.
            Err(_) => {}
        }
    }

    /// Open a location from the picker. Deep links use the same route.
    async fn open_location(ctx: Ctx, id: String) {
        if let Ok(location_id) = routes::LocationsDetailLocationId::try_from(id) {
            ctx.navigate(routes::LocationsDetail { location_id });
        }
    }
}

#[cfg(test)]
#[path = "index.tests.rs"]
mod tests;