//! Exercise the generated session and inspect only its renderer messages.

use super::*;
use serde_json::{Value, json};
use std::sync::Arc;
use tertium_session::{Batch, Event, SessionError, TertiumAppSession};

struct Host {
    session: TertiumAppSession,
    page: u32,
    surface: &'static str,
}

impl Host {
    /// Start a real app with a no-op wake registration. All portfolio actions are synchronous.
    fn open() -> Self {
        let mut session = crate::__tertium_open_compiled_session(Arc::new(|| {})).unwrap();
        let start = session
            .dispatch_event(Event::Startup {
                path: Some("/".into()),
                foreground: true,
            })
            .unwrap();
        let seed = &start.messages[1]["updateDataModel"]["value"];
        assert_eq!(seed["language"], json!(["en-US"]));
        for private in ["validation_code", "hidden", "range", "languageTag"] {
            assert!(seed.get(private).is_none());
        }
        let mut host = Self {
            session,
            page: 0,
            surface: "",
        };
        assert_eq!(host.attach(start).language_tag.as_deref(), Some("en-US"));
        host
    }

    /// Follow the mount rather than assuming a page ID.
    fn attach(&mut self, batch: Batch) -> Batch {
        let mount = batch.mount.unwrap();
        self.page = mount.page_instance_id.unwrap();
        self.surface = mount.surface_id.unwrap();
        self.session
            .dispatch_event(Event::Attached {
                page_instance_id: self.page,
            })
            .unwrap()
    }

    /// Let the generated handler check the source and payload.
    fn action(&mut self, name: &str, source: &str, context: Value) -> Result<Batch, SessionError> {
        self.session.dispatch_event(Event::Action {
            page_instance_id: self.page,
            name: name.into(),
            surface_id: self.surface.into(),
            source_component_id: source.into(),
            context,
        })
    }

    /// Submit the picker draft as the browser would.
    fn german(&mut self) -> Batch {
        self.action(
            "apply_language",
            "apply_language",
            json!({"language": ["de-DE"]}),
        )
        .unwrap()
    }
}

/// Read one structured A2UI field update, never a reconstructed baseline.
fn field<'a>(batch: &'a Batch, path: &str) -> &'a Value {
    let update = batch
        .messages
        .iter()
        .map(|m| &m["updateDataModel"])
        .find(|u| u["path"] == path)
        .unwrap();
    &update["value"]
}

#[test]
fn range_updates_plot_summary_and_list_together() {
    let mut host = Host::open();
    // January is already visible. Re-selecting it publishes nothing.
    assert!(
        host.action("january", "january", json!({}))
            .unwrap()
            .messages
            .is_empty()
    );
    for (action, source, expected_days, expected_summary) in [
        ("late_january", "late", &[12, 18, 25][..], "3 observations"),
        ("february", "february", &[][..], "No observations"),
        (
            "january",
            "january",
            &[2, 7, 12, 18, 25][..],
            "5 observations",
        ),
    ] {
        let batch = host.action(action, source, json!({})).unwrap();
        assert_eq!(batch.messages.len(), 1);
        let view = field(&batch, "/performance");
        assert!(
            view["summary"]
                .as_str()
                .unwrap()
                .starts_with(expected_summary)
        );
        let points = view["points"].as_array().unwrap();
        let rows = view["rows"].as_array().unwrap();
        assert_eq!(points.len(), expected_days.len());
        assert_eq!(rows.len(), expected_days.len());
        for ((point, row), &day) in points.iter().zip(rows).zip(expected_days) {
            assert_eq!(point["x"].as_f64(), Some(f64::from(day)));
            let cents = (point["y"].as_f64().unwrap() * 100.0).round() as u32;
            assert_eq!(
                row["label"],
                format!("01/{day:02}/2025: {}", Locale::English.usd(cents))
            );
        }
    }
}

#[test]
fn locale_reformats_current_views_and_error_without_replacing_drafts() {
    let mut host = Host::open();
    // Both checks run before the first successful removal.
    let row = json!({"row_id": "harbor-bonds"});
    assert!(
        host.action("remove_holding", "validate", row.clone())
            .is_err()
    );
    assert!(
        host.action("remove_holding", "grid", json!({"row_id": 1}))
            .is_err()
    );
    let removed = host.action("remove_holding", "grid", row).unwrap();
    assert_eq!(field(&removed, "/grid")["rows"][0]["id"], "northwind-index");
    host.action("late_january", "late", json!({})).unwrap();
    let validation = host
        .action("validate", "validate", json!({"note": "draft"}))
        .unwrap();
    assert_eq!(validation.messages.len(), 1);
    assert_eq!(
        field(&validation, "/validation_message"),
        "Enter at least six characters."
    );
    let switched = host.german();
    assert_eq!(switched.language_tag.as_deref(), Some("de-DE"));
    assert_eq!(
        switched
            .messages
            .iter()
            .map(|m| m["updateDataModel"]["path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["/labels", "/grid", "/performance", "/validation_message"]
    );
    assert_eq!(
        field(&switched, "/validation_message"),
        "Geben Sie mindestens sechs Zeichen ein."
    );
    let rows = field(&switched, "/grid")["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["cells"][1]["text"], "84.506,25\u{a0}$");
    assert_eq!(
        field(&switched, "/performance")["rows"][0]["label"],
        "12.01.2025: 103.329,50\u{a0}$"
    );
}

#[test]
fn typed_navigation_keeps_language_only_in_the_current_session() {
    let mut first = Host::open();
    let mut second = Host::open();
    first.german();
    // Each session opens the same typed route on this thread.
    for (host, tag, heading) in [
        (&mut first, "de-DE", "Anteile: 275"),
        (&mut second, "en-US", "Units: 275"),
    ] {
        let detail = host
            .action("open_holding", "grid", json!({"row_id": "harbor-bonds"}))
            .unwrap();
        assert_eq!(
            detail.history.as_ref().unwrap().path,
            "/holdings/harbor-bonds"
        );
        let record = host.attach(detail);
        assert_eq!(record.language_tag.as_deref(), Some(tag));
        assert_eq!(field(&record, "/units"), heading);
    }
    let back = first.action("back", "back", json!({})).unwrap();
    let list = first.attach(back);
    assert_eq!(field(&list, "/language"), &json!(["de-DE"]));
    assert_eq!(field(&list, "/labels")["title"], "Depotübersicht");
    first.session.close();
    Host::open(); // A new session must start in English.
}
