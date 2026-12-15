//! Settings page: the language choice, the dark-mode toggle, and About.
//!
//! Basic controls fire no change action, so the language picker applies
//! through an explicit button and the theme toggle states its own mode.

use crate::{
    labels,
    store::{HostStore, Language, StoredTheme, Store},
    Init,
};
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App>;

/// The visible model. The picker draft lives in the renderer until Apply.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    /// Every Settings string in the active language.
    labels: labels::SettingsLabels,
    /// The picker's selection, as storage codes.
    language: Vec<String>,
    /// The theme toggle's state-bearing label.
    dark_label: String,
    /// The explanation when a theme change did not save.
    theme_status: String,
    /// Confirmation after clearing the cached weather reports.
    cache_status: String,
}

impl Default for Model {
    /// Seed the first view in English before `load` reads the session.
    fn default() -> Self {
        let labels = labels::settings(Language::default());
        let dark_label = labels.dark_off.clone();
        Self {
            labels,
            language: vec![Language::default().code().to_owned()],
            dark_label,
            theme_status: String::new(),
            cache_status: String::new(),
        }
    }
}

/// The toggle label for the stored choice; System reads as off.
fn dark_label(is_dark: bool, labels: &labels::SettingsLabels) -> String {
    if is_dark {
        labels.dark_on.clone()
    } else {
        labels.dark_off.clone()
    }
}

struct Settings;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl Settings {
    /// Restore both preferences into the visible model, including direct visits.
    async fn load(ctx: Ctx) {
        let (language, theme) = ctx.app(|app| (app.language, app.theme));
        ctx.set_language_tag(language.code());
        let labels = labels::settings(language);
        ctx.update(|m| {
            m.labels = labels;
            m.language = vec![language.code().to_owned()];
            m.dark_label = dark_label(theme == Some(StoredTheme::Dark), &m.labels);
        });
    }

    /// Apply the picker's choice across the session and store it. The session
    /// change stands even if the choice did not save, and only an explicit
    /// `en`/`es` choice is ever stored.
    async fn apply_language(ctx: Ctx, language: Vec<String>) {
        let explicit =
            Language::from_code(language.first().map_or("", String::as_str));
        let chosen = explicit.unwrap_or_else(|| ctx.app(|app| app.language));
        ctx.app_mut(|app| app.language = chosen);
        ctx.set_language_tag(chosen.code());
        ctx.set_drawer_labels(labels::drawer(chosen));
        // A failed save keeps the session language; the choice still applies.
        if explicit.is_some() {
            let _ = HostStore(&ctx.system().storage())
                .set(crate::store::LANGUAGE_KEY, chosen.code())
                .await;
        }
        let labels = labels::settings(chosen);
        let theme = ctx.app(|app| app.theme);
        ctx.update(|m| {
            m.labels = labels;
            m.language = vec![chosen.code().to_owned()];
            m.dark_label = dark_label(theme == Some(StoredTheme::Dark), &m.labels);
        });
    }

    /// Toggle between light and dark, applying through the session and
    /// storing the choice after the first change.
    async fn toggle_theme(ctx: Ctx) {
        let current = ctx.app(|app| app.theme);
        // System and light both toggle to dark; dark toggles to light.
        let next = match current {
            Some(StoredTheme::Dark) => StoredTheme::Light,
            _ => StoredTheme::Dark,
        };
        let is_dark = next == StoredTheme::Dark;
        let mode = next.theme_mode();
        // A failed save keeps the session change and explains it.
        let saved = HostStore(&ctx.system().storage())
            .set(crate::store::THEME_KEY, &next)
            .await
            .is_ok();
        ctx.app_mut(|app| app.theme = Some(next));
        ctx.set_theme_mode(mode);
        let language = ctx.app(|app| app.language);
        let labels = labels::settings(language);
        ctx.update(|m| {
            m.dark_label = dark_label(is_dark, &labels);
            m.theme_status = if saved {
                String::new()
            } else {
                labels.theme_not_saved.clone()
            };
        });
    }

    /// Confirm cleanup only when every saved report could be removed.
    async fn clear_cache(ctx: Ctx) {
        ctx.update(|m| m.cache_status.clear());
        let (reports, ids) = ctx.app(|app| {
            let ids = match &app.init {
                Init::Ready(list) => list.iter().map(|record| record.id()).collect(),
                Init::Failed => None,
            };
            (app.reports.clone(), ids)
        });
        let cleared = reports.clear(&ctx.system().storage(), ids).await;
        ctx.update(|m| {
            m.cache_status = if cleared {
                m.labels.cache_cleared.clone()
            } else {
                m.labels.cache_clear_failed.clone()
            };
        });
    }
}

#[cfg(test)]
#[path = "settings.tests.rs"]
mod tests;