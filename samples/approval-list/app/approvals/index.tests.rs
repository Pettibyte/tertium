//! Drive the compiled app with a fake host. No wall clock or browser storage is needed.

use super::*;
use serde_json::{Value, json};
use std::sync::Arc;
use tertium_session::{
    Batch, Event, NavigationMode, Outcome, RequestKind, RequestTag, TertiumAppSession,
};

struct Host {
    session: TertiumAppSession,
    page: u32,
}

impl Host {
    /// Open the list by direct link and leave attachment under test control.
    fn open() -> Self {
        let mut session = crate::__tertium_open_compiled_session(Arc::new(|| {})).unwrap();
        let start = session
            .dispatch_event(Event::Startup {
                path: Some("/approvals".into()),
                foreground: true,
            })
            .unwrap();
        let seed = &start.messages[1]["updateDataModel"]["value"];
        assert_eq!(seed["filter_ready"], false);
        assert_eq!(seed["resume_status"], "");
        Self {
            session,
            page: start.mount.unwrap().page_instance_id.unwrap(),
        }
    }

    /// Attach or recreate the current view.
    fn attach(&mut self) -> Batch {
        self.session
            .dispatch_event(Event::Attached {
                page_instance_id: self.page,
            })
            .unwrap()
    }

    /// Send a checked list action with a renderer-owned draft.
    fn action(&mut self, name: &str, source: &str, context: Value) -> Batch {
        self.session
            .dispatch_event(Event::Action {
                page_instance_id: self.page,
                name: name.into(),
                surface_id: "approval_list".into(),
                source_component_id: source.into(),
                context,
            })
            .unwrap()
    }

    /// Submit the filter as it was at click time.
    fn refresh(&mut self, filter: &str) -> Batch {
        self.action("refresh", "refresh", json!({"filter": filter}))
    }

    /// Simulate a platform transition without recreating the view.
    fn signal(&mut self, foreground: bool) -> Batch {
        self.session
            .dispatch_event(Event::Lifecycle { foreground })
            .unwrap()
    }

    /// Deliver a host response with the original IDs, even after navigation.
    fn result(&mut self, batch: &Batch, kind: RequestTag, outcome: Outcome) -> Batch {
        let [request] = batch.requests.as_slice() else {
            panic!("expected one request, got {}", batch.requests.len());
        };
        self.session
            .dispatch_event(Event::Result {
                session_id: batch.session_id,
                page_instance_id: request.page_instance_id,
                request_id: request.request_id,
                request_kind: kind,
                outcome,
            })
            .unwrap()
    }

    /// Completion may publish rows and status, but never the live filter.
    fn finish(&mut self, batch: &Batch, status: &str, records: Option<&[&str]>) {
        let completion = self.result(batch, RequestTag::Delay, Outcome::Ok { value: None });
        let mut expected = Vec::new();
        if let Some(ids) = records {
            let rows = ids
                .iter()
                .map(|id| json!({"id": id, "label": crate::request_title(id).unwrap()}))
                .collect::<Vec<_>>();
            expected.push(("/rows", json!(rows)));
        }
        expected.push(("/status", json!(status)));
        assert_updates(&completion, &expected);
        assert!(completion.requests.is_empty());
    }

    /// Navigate using the normal access checks.
    fn navigate(&mut self, path: &str) -> Batch {
        self.session
            .dispatch_event(Event::Navigate {
                path: path.into(),
                mode: NavigationMode::Push,
            })
            .unwrap()
    }
}

/// Check order and absence of unrelated fields at the A2UI boundary.
fn assert_updates(batch: &Batch, expected: &[(&str, Value)]) {
    assert!(batch.mount.is_none() && batch.history.is_none());
    assert_eq!(batch.messages.len(), expected.len());
    for (message, (path, value)) in batch.messages.iter().zip(expected) {
        let update = &message["updateDataModel"];
        assert_eq!(update["path"], *path);
        assert_eq!(&update["value"], value);
    }
}

/// A duplicate or stale event must not start work or change the view.
fn quiet(batch: Batch) {
    assert_updates(&batch, &[]);
    assert!(batch.requests.is_empty());
}

#[test]
fn restore_and_refresh_keep_one_request_in_flight() {
    let mut host = Host::open();
    let loading = host.attach();
    assert_updates(&loading, &[("/status", json!("Loading approvals…"))]);
    // A delayed preference must be applied before exposing the editor.
    quiet(host.refresh("empty"));
    let load = host.result(
        &loading,
        RequestTag::StorageGet,
        Outcome::Ok {
            value: Some(json!("travel").to_string()),
        },
    );
    assert_updates(
        &load,
        &[("/filter", json!("travel")), ("/filter_ready", json!(true))],
    );
    quiet(host.refresh("laptop"));
    host.finish(&load, "Approvals loaded.", Some(&["travel-17"]));

    let empty = host.refresh("empty");
    host.finish(&empty, "No approvals found.", Some(&[]));
    let failed = host.refresh("retry");
    let retry_message = "Could not load approvals. Select Refresh to retry.";
    // Rows are already empty. A failed result changes only status.
    host.finish(&failed, retry_message, None);
    let changed = host.refresh("RETRY");
    host.finish(&changed, retry_message, None);
    let retry = host.refresh("RETRY");
    host.finish(&retry, "Approvals loaded.", Some(&["travel-17"]));

    let slow = host.refresh("slow");
    assert!(matches!(
        slow.requests[0].kind,
        RequestKind::Delay { ms: 2000 }
    ));
    assert_updates(&slow, &[("/status", json!("Loading approvals…"))]);
    let translated = host.action("translate_status", "translate", json!({}));
    assert_updates(
        &translated,
        &[("/status", json!("Genehmigungen werden geladen…"))],
    );
    quiet(host.refresh("laptop"));
    host.finish(&slow, "Genehmigungen geladen.", Some(&["supplies-09"]));
    let next = host.refresh("laptop");
    host.finish(&next, "Genehmigungen geladen.", Some(&["laptop-42"]));
}

#[test]
fn foreground_reminds_once_without_reloading_or_resubmitting() {
    let mut host = Host::open();
    let mut other = Host::open();
    let loading = host.attach();
    let delay = host.result(&loading, RequestTag::StorageGet, Outcome::Missing);
    // Duplicate signals and view recreation do not trigger another storage read.
    quiet(host.signal(true));
    quiet(host.signal(false));
    quiet(host.signal(false));
    let resumed = host.signal(true);
    assert_updates(&resumed, &[("/resume_status", json!(REMINDER))]);
    assert!(resumed.requests.is_empty());
    quiet(host.signal(true));
    quiet(host.attach());
    host.finish(
        &delay,
        "Approvals loaded.",
        Some(&["laptop-42", "travel-17"]),
    );
    assert_updates(&other.attach(), &[("/status", json!("Loading approvals…"))]);

    // A transition before attachment is visible to load, not a second load.
    let mut early = Host::open();
    quiet(early.signal(false));
    quiet(early.signal(true));
    let load = early.attach();
    assert_updates(
        &load,
        &[
            ("/status", json!("Loading approvals…")),
            ("/resume_status", json!(REMINDER)),
        ],
    );
    assert_eq!(load.requests.len(), 1);
}

#[test]
fn access_and_late_results_are_scoped_to_the_session_and_page() {
    let mut first = Host::open();
    let mut second = Host::open();
    let loading = first.attach();
    let abandoned = first.result(&loading, RequestTag::StorageGet, Outcome::Missing);
    let path = "/approvals/laptop-42";
    let login = first.navigate(path);
    assert_eq!(login.history.unwrap().path, "/sign-in");
    first.page = login.mount.unwrap().page_instance_id.unwrap();
    quiet(first.attach());
    quiet(first.result(&abandoned, RequestTag::Delay, Outcome::Ok { value: None }));
    let detail = first
        .session
        .dispatch_event(Event::Action {
            page_instance_id: first.page,
            name: "submit".into(),
            surface_id: "approval_sign_in".into(),
            source_component_id: "submit".into(),
            context: json!({"code": "demo"}),
        })
        .unwrap();
    assert_eq!(detail.history.unwrap().path, path);
    // Another route in this session retains access, but another session does not.
    let travel = "/approvals/travel-17";
    assert_eq!(first.navigate(travel).history.unwrap().path, travel);
    assert_eq!(second.navigate(path).history.unwrap().path, "/sign-in");
    first.session.close();
    assert_eq!(
        Host::open().navigate(path).history.unwrap().path,
        "/sign-in"
    );
}
