//! Approval list controller. The fixture uses a timer, not a network service.

use crate::{App, Language, SAVED_ROUTE_KEY, routes};
use tertium::{ActionContext, PageAccess, RequestError, StorageError};

const FILTER_KEY: &str = "approval-filter";
const REMINDER: &str = "Back in approvals. Select Refresh to check for changes.";

#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    filter: String,
    filter_ready: bool,
    rows: Vec<Row>,
    status: String,
    storage_status: String,
    resume_status: String,
}

#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Row {
    id: String,
    label: String,
}

#[derive(Default)]
enum LoadState {
    #[default]
    Idle,
    Loading,
    Failed {
        filter: String,
    },
    Ready,
}

impl LoadState {
    /// Display text never determines whether a request can start or retry.
    fn message(&self, language: Language, empty: bool) -> &'static str {
        let (english, german) = match self {
            Self::Idle => return "",
            Self::Loading => ("Loading approvals…", "Genehmigungen werden geladen…"),
            Self::Failed { .. } => (
                "Could not load approvals. Select Refresh to retry.",
                "Laden fehlgeschlagen. Wählen Sie Refresh für einen neuen Versuch.",
            ),
            Self::Ready if empty => ("No approvals found.", "Keine Genehmigungen gefunden."),
            Self::Ready => ("Approvals loaded.", "Genehmigungen geladen."),
        };
        match language {
            Language::English => english,
            Language::German => german,
        }
    }
}

type Ctx = ActionContext<Model, App, LoadState>;
struct ApprovalList;

#[tertium::page(access = PageAccess::Public, model = Model, local = LoadState)]
impl ApprovalList {
    /// Reserve the request before storage. The editor stays hidden until restore finishes.
    async fn load(ctx: Ctx) {
        begin(&ctx);
        show_reminder(&ctx);
        let saved = ctx.system().storage().get::<String>(FILTER_KEY).await;
        let filter = match saved {
            Ok(value) => value.unwrap_or_default(),
            Err(_) => {
                ctx.update(|m| m.storage_status = "Could not read the saved filter.".into());
                String::new()
            }
        };
        ctx.update(|m| {
            m.filter.clone_from(&filter);
            m.filter_ready = true;
        });
        complete_list(&ctx, filter, false).await;
    }

    /// Do not repeat load or submit a draft when the app returns.
    async fn foreground(ctx: Ctx) {
        show_reminder(&ctx);
    }

    /// Only the exact failed filter counts as a retry.
    async fn refresh(ctx: Ctx, filter: String) {
        if ctx.local(|s| matches!(s, LoadState::Loading)) {
            return;
        }
        let retry = ctx.local(|s| matches!(s, LoadState::Failed { filter: old } if old == &filter));
        begin(&ctx);
        complete_list(&ctx, filter, retry).await;
    }

    /// Switch status language even while a request is pending.
    async fn translate_status(ctx: Ctx) {
        ctx.app_mut(|app| {
            app.status_language = match app.status_language {
                Language::English => Language::German,
                Language::German => Language::English,
            };
        });
        let language = ctx.app(|app| app.status_language);
        let empty = ctx.read(|m| m.rows.is_empty());
        let message = ctx.local(|s| s.message(language, empty));
        ctx.update(|m| m.status = message.into());
    }

    /// Let the router enforce the detail page's sign-in requirement.
    async fn open_request(ctx: Ctx, request_id: String) {
        if let Ok(request_id) = routes::ApprovalsDetailRequestId::try_from(request_id) {
            ctx.navigate(routes::ApprovalsDetail { request_id });
        }
    }

    /// Save a path, never an access decision.
    async fn save_route(ctx: Ctx) {
        let route: tertium::Route = routes::Approvals.into();
        let path = route.path().expect("the list has a concrete path");
        let message = match ctx.system().storage().set(SAVED_ROUTE_KEY, &path).await {
            Ok(()) => "Approval list saved as the start page.",
            Err(_) => "Could not save the start page.",
        };
        ctx.update(|m| m.storage_status = message.into());
    }

    /// Save the submitted value, not the initial filter in the model.
    async fn save_filter(ctx: Ctx, filter: String) {
        let message = match ctx.system().storage().set(FILTER_KEY, &filter).await {
            Ok(()) => "Filter saved.",
            Err(StorageError::Request(RequestError::Quota)) => "Storage is full. Filter not saved.",
            Err(StorageError::Request(RequestError::Unavailable)) => {
                "Storage is unavailable. Filter not saved."
            }
            Err(_) => "Could not save the filter.",
        };
        ctx.update(|m| m.storage_status = message.into());
    }

    /// Removing a preference leaves the live draft intact.
    async fn forget_filter(ctx: Ctx) {
        let message = match ctx.system().storage().remove(FILTER_KEY).await {
            Ok(()) => "Saved filter removed.",
            Err(_) => "Could not remove the saved filter.",
        };
        ctx.update(|m| m.storage_status = message.into());
    }
}

/// A return before attachment is consumed by load instead of foreground.
fn show_reminder(ctx: &Ctx) {
    if ctx.app(|app| app.refresh_due) {
        ctx.app_mut(|app| app.refresh_due = false);
        ctx.update(|m| m.resume_status = REMINDER.into());
    }
}

/// Claim the only request slot before the first await.
fn begin(ctx: &Ctx) {
    ctx.local_mut(|s| *s = LoadState::Loading);
    let language = ctx.app(|app| app.status_language);
    ctx.update(|m| {
        m.resume_status.clear();
        m.status = LoadState::Loading.message(language, false).into();
    });
}

/// Read the current language after the delay. Never replace the renderer's filter draft.
async fn complete_list(ctx: &Ctx, filter: String, retrying: bool) {
    let key = filter.trim().to_ascii_lowercase();
    let delay_ms = if key == "slow" { 2000 } else { 40 };
    let result = if ctx.delay(delay_ms).await.is_ok() {
        fixture(&key, retrying)
    } else {
        Err(())
    };
    let (state, rows) = match result {
        Ok(rows) => (LoadState::Ready, rows),
        Err(()) => (LoadState::Failed { filter }, Vec::new()),
    };
    let status = state.message(ctx.app(|app| app.status_language), rows.is_empty());
    ctx.local_mut(|s| *s = state);
    ctx.update(|m| {
        m.rows = rows;
        m.status = status.into();
    });
}

/// The retry fixture fails until the same filter is submitted twice.
fn fixture(filter: &str, retrying: bool) -> Result<Vec<Row>, ()> {
    let ids: &[&str] = match filter {
        "" => &["laptop-42", "travel-17"],
        "laptop" => &["laptop-42"],
        "travel" => &["travel-17"],
        "retry" if retrying => &["travel-17"],
        "retry" => return Err(()),
        "slow" => &["supplies-09"],
        _ => &[],
    };
    Ok(ids
        .iter()
        .map(|&id| Row {
            id: id.into(),
            label: crate::request_title(id)
                .expect("fixture record exists")
                .into(),
        })
        .collect())
}

#[cfg(test)]
#[path = "index.tests.rs"]
mod tests;
