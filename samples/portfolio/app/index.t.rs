//! Main portfolio page. Draft fields stay in the host until an action reads them.

use crate::{
    locale::Locale,
    portfolio::{self, HOLDINGS, Performance, Range},
    routes,
};
use tertium::{ActionContext, PageAccess};
use tertium_controls::Grid;

#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Labels {
    title: String,
    language: String,
    apply_language: String,
    performance: String,
    january: String,
    late: String,
    february: String,
    form: String,
    note: String,
    validate: String,
    open: String,
    remove: String,
}

/// Keep the grid actions and page controls in the same language.
fn labels(locale: Locale) -> Labels {
    let tr = |en, de| locale.text(en, de).into();
    Labels {
        title: tr("Portfolio", "Depotübersicht"),
        language: tr("Language", "Sprache"),
        apply_language: tr("Apply language", "Sprache übernehmen"),
        performance: tr("Portfolio performance", "Wertentwicklung des Depots"),
        january: tr("January 2025", "Januar 2025"),
        late: tr("January 12–31, 2025", "12.–31. Januar 2025"),
        february: tr("February 2025", "Februar 2025"),
        form: tr("Review note", "Prüfvermerk"),
        note: tr(
            "Note for your next portfolio review",
            "Anmerkung für Ihre nächste Überprüfung des Wertpapierdepots",
        ),
        validate: tr("Check note", "Anmerkung prüfen"),
        open: tr("Open holding", "Position öffnen"),
        remove: tr("Remove holding", "Position aus der Liste entfernen"),
    }
}

#[derive(Default, Clone, Copy)]
enum Validation {
    #[default]
    Unchecked,
    TooShort,
    Accepted,
}

impl Validation {
    /// Translate the last validation result without submitting the draft again.
    fn message(self, locale: Locale) -> &'static str {
        match self {
            Self::Unchecked => "",
            Self::TooShort => locale.text(
                "Enter at least six characters.",
                "Geben Sie mindestens sechs Zeichen ein.",
            ),
            Self::Accepted => locale.text(
                "Note is ready for review.",
                "Die Anmerkung ist zur Überprüfung bereit.",
            ),
        }
    }
}

#[derive(Default)]
struct Local {
    hidden: Vec<String>,
    range: Range,
    validation: Validation,
}

#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    language: Vec<String>,
    labels: Labels,
    grid: Grid,
    performance: Performance,
    note: String,
    validation_message: String,
}

impl Default for Model {
    /// Seed the first view in the default language.
    fn default() -> Self {
        let locale = Locale::default();
        Self {
            language: vec![locale.tag().into()],
            labels: labels(locale),
            grid: portfolio::grid(locale, &[]),
            performance: portfolio::performance(locale, Range::default()),
            note: String::new(),
            validation_message: String::new(),
        }
    }
}

type Ctx = ActionContext<Model, crate::App, Local>;
struct Portfolio;

#[tertium::page(access = PageAccess::Public, model = Model, local = Local)]
impl Portfolio {
    /// Restore the session language only when a fresh page differs from the seed.
    async fn load(ctx: Ctx) {
        let locale = ctx.app(|app| app.locale);
        ctx.set_language_tag(locale.tag());
        if matches!(locale, Locale::German) {
            ctx.update(|m| m.language = vec![locale.tag().into()]);
            translate(&ctx, locale);
        }
    }

    /// Only open holdings in the fixture.
    async fn open_holding(ctx: Ctx, row_id: String) {
        if !HOLDINGS.iter().any(|holding| holding.id == row_id) {
            return;
        }
        if let Ok(holding_id) = routes::HoldingsDetailHoldingId::try_from(row_id) {
            ctx.navigate(routes::HoldingsDetail { holding_id });
        }
    }

    /// Hide the row on this page without changing the canonical holdings.
    async fn remove_holding(ctx: Ctx, row_id: String) {
        if !ctx.read(|m| m.grid.rows.iter().any(|row| row.id == row_id)) {
            return;
        }
        ctx.update(|m| m.grid.rows.retain(|row| row.id != row_id));
        ctx.local_mut(|s| s.hidden.push(row_id));
    }

    /// Show the complete January series.
    async fn january(ctx: Ctx) {
        select_range(&ctx, Range::January);
    }

    /// Show only the last three readings.
    async fn late_january(ctx: Ctx) {
        select_range(&ctx, Range::JanuaryLate);
    }

    /// Exercise the empty series.
    async fn february(ctx: Ctx) {
        select_range(&ctx, Range::February);
    }

    /// Keep the result, not a second copy of the note.
    async fn validate(ctx: Ctx, note: String) {
        let validation = if note.trim().chars().take(6).count() == 6 {
            Validation::Accepted
        } else {
            Validation::TooShort
        };
        ctx.local_mut(|s| s.validation = validation);
        let locale = ctx.app(|app| app.locale);
        ctx.update(|m| m.validation_message = validation.message(locale).into());
    }

    /// Change this session's language without replacing either draft.
    async fn apply_language(ctx: Ctx, language: Vec<String>) {
        let locale = Locale::from_tag(language.first().map_or("", String::as_str));
        ctx.app_mut(|app| app.locale = locale);
        ctx.set_language_tag(locale.tag());
        translate(&ctx, locale);
    }
}

/// The chart and accessible readings always change together.
fn select_range(ctx: &Ctx, range: Range) {
    ctx.local_mut(|s| s.range = range);
    let locale = ctx.app(|app| app.locale);
    ctx.update(|m| m.performance = portfolio::performance(locale, range));
}

/// Read page-local facts before borrowing the visible model.
fn translate(ctx: &Ctx, locale: Locale) {
    let (grid, range, validation) =
        ctx.local(|s| (portfolio::grid(locale, &s.hidden), s.range, s.validation));
    ctx.update(|m| {
        m.labels = labels(locale);
        m.grid = grid;
        m.performance = portfolio::performance(locale, range);
        m.validation_message = validation.message(locale).into();
    });
}

#[cfg(test)]
#[path = "index.tests.rs"]
mod tests;
