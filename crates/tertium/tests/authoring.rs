//! Exercise the generated route adapters, including state that must never reach JSON.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tertium::{
    __private::AppState, AccessDecision, ActionContext, Lifecycle, PageAccess, PageModel, Route,
    RouteSpec, SessionError, StartupContext, TertiumAppSession, Value, json, serde,
};
use tertium_session::{Batch, Event, NavigationMode};

#[derive(Default)]
struct App {
    started: bool,
    transitions: Vec<Lifecycle>,
    visits: usize,
    retained: Option<Ctx>,
}

#[derive(Default)]
struct Local {
    returns: usize,
}

type Ctx = ActionContext<Model, App, Local>;

#[derive(Default, Clone, PartialEq, PageModel, serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    status: String,
    rows: Vec<Row>,
    r#type: String,
}

// Only the dirty-field test installs a nonempty list.
static CLONES: AtomicUsize = AtomicUsize::new(0);
static SERIALIZATIONS: AtomicUsize = AtomicUsize::new(0);

#[derive(PartialEq, PageModel, serde::Deserialize)]
#[serde(crate = "tertium::serde", deny_unknown_fields)]
struct Row {
    id: u32,
}

impl Clone for Row {
    fn clone(&self) -> Self {
        // A second update in the same turn must not copy rows again.
        CLONES.fetch_add(1, Ordering::Relaxed);
        Self { id: self.id }
    }
}

impl serde::Serialize for Row {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Fail after the status field to test atomic publication.
        SERIALIZATIONS.fetch_add(1, Ordering::Relaxed);
        if self.id == 0 {
            return Err(serde::ser::Error::custom("invalid row"));
        }
        json!({"id": self.id}).serialize(serializer)
    }
}

#[derive(Clone)]
struct Destination;

impl TryFrom<&Route> for Destination {
    type Error = SessionError;

    fn try_from(route: &Route) -> Result<Self, Self::Error> {
        // Match the generated destination adapter used by both access and load.
        if route.pattern() == "/" {
            Ok(Self)
        } else {
            Err(SessionError::InvalidRoute)
        }
    }
}

struct Page;

#[tertium::page(access = PageAccess::Authenticated, model = Model, local = Local, route = Destination)]
impl Page {
    fn access(app: &App, _route: Destination) -> AccessDecision {
        // The startup hook must finish before this policy runs.
        if app.started {
            AccessDecision::Allow
        } else {
            AccessDecision::Forbidden
        }
    }

    fn load(ctx: Ctx, _route: Destination) {
        // A synchronous load gets fresh local state and finishes on attachment.
        assert_eq!(ctx.local(|s| s.returns), 0);
        ctx.app_mut(|app| {
            app.visits += 1;
            app.retained = Some(ctx.clone());
        });
    }

    async fn foreground(ctx: Ctx) {
        // The app sees the transition before the page does.
        assert_eq!(
            ctx.app(|a| a.transitions.last().copied()),
            Some(Lifecycle::Foregrounded)
        );
        ctx.local_mut(|s| s.returns += 1);
        let n = ctx.local(|s| s.returns);
        ctx.update(|m| m.status = format!("return {n}"));
    }

    fn submit(ctx: Ctx, rows: Vec<Row>, r#type: String) {
        // Mutation order must not affect publication order.
        ctx.update(|m| {
            m.r#type = r#type;
            m.rows = rows;
        });
        let count = ctx.read(|m| m.rows.len());
        ctx.update(|m| m.status = format!("{count} rows"));
    }

    async fn reset(ctx: Ctx) {
        // The temporary type change must disappear from the batch.
        let original = ctx.read(|m| m.r#type.clone());
        ctx.update(|m| m.r#type.clear());
        ctx.update(|m| {
            m.r#type = original;
            m.status.clear();
        });
    }

    #[cfg(any())]
    async fn not_built(_ctx: Ctx) {
        // A disabled handler cannot appear in the contract.
        unreachable!()
    }
}

fn open() -> (TertiumAppSession, AppState<App>, u32) {
    // Most tests exercise saved-route selection.
    launch(None)
}

fn launch(path: Option<String>) -> (TertiumAppSession, AppState<App>, u32) {
    // Capture the same app in initialization, startup, access and lifecycle adapters.
    let app = AppState::new(App::default());
    let initialize = app.clone();
    let explicit = path.is_some();
    let startup = app.clone();
    let policy = app.clone();
    let factory = app.clone();
    let lifecycle = app.clone();
    let route = RouteSpec {
        pattern: "/",
        sign_in: false,
        surface_id: "form",
        surface_json: r#"{"version":"1.0","createSurface":{"surfaceId":"form"}}"#,
        access: Box::new(move |route| __tertium_access(route, &policy)),
        configure: Box::new(move |session, route| {
            __tertium_configure_route(
                session,
                &[("submit", "button"), ("reset", "button")],
                route,
                &factory,
            )
        }),
    };
    let mut session = TertiumAppSession::open_routed(
        vec![route],
        Some(Box::new(move |page| {
            let ctx = StartupContext::__from_page(page, &startup);
            Box::pin(async move {
                assert!(!explicit && ctx.app(|a| a.started));
                Some(Route::new("/", []))
            })
        })),
        Some(Box::new(move |event| {
            lifecycle.lifecycle(event, |app, e| app.transitions.push(e))
        })),
        Arc::new(|| {}),
    )
    .unwrap()
    .with_initializer(move |page| async move {
        let ctx = StartupContext::__from_page(page, &initialize);
        ctx.app_mut(|a| a.started = true);
    });
    let mount = session
        .dispatch_event(Event::Startup {
            path,
            foreground: true,
        })
        .unwrap();
    assert_eq!(
        mount.messages[1]["updateDataModel"]["value"],
        json!({"status":"", "rows":[], "type":""})
    );
    let id = mount.mount.unwrap().page_instance_id.unwrap();
    session
        .dispatch_event(Event::Attached {
            page_instance_id: id,
        })
        .unwrap();
    (session, app, id)
}

fn action(id: u32, name: &str, context: Value) -> Event {
    // All registered actions share one checked source in this fixture.
    Event::Action {
        page_instance_id: id,
        name: name.into(),
        surface_id: "form".into(),
        source_component_id: "button".into(),
        context,
    }
}

fn changes(batch: &Batch) -> Vec<(&str, &Value)> {
    // Preserve message order while comparing only the A2UI payload.
    batch
        .messages
        .iter()
        .map(|m| {
            let update = &m["updateDataModel"];
            (update["path"].as_str().unwrap(), &update["value"])
        })
        .collect()
}

#[test]
fn deep_link_initializes_shared_state_before_access() {
    // Access would be forbidden if the incoming link skipped initialization.
    let (mut session, app, _) = launch(Some("/".into()));
    assert_eq!(app.read(|a| a.visits), 1);
    session.close();
}

#[test]
fn typed_payloads_and_turn_boundaries() {
    // Neither the context nor either lifecycle hook is an action argument.
    assert_eq!(
        __tertium_contract(),
        json!({
            "access":"authenticated", "signIn":false, "accessHook":true,
            "model":{"status":"string", "rows":[{"id":"integer"}], "type":"string"},
            "actions":{"submit":{"rows":[{"id":"integer"}], "type":"string"}, "reset":{}}
        })
    );
    let (mut session, app, id) = open();
    for bad in [
        json!({}),
        json!({"rows":false,"type":"work"}),
        json!([[], "work"]),
        json!({"rows":[],"type":"work","extra":true}),
    ] {
        assert_eq!(
            session
                .dispatch_event(action(id, "submit", bad))
                .unwrap_err(),
            SessionError::InvalidContext
        );
    }
    for bad in [json!({"extra":true}), json!([]), Value::Null] {
        assert_eq!(
            session
                .dispatch_event(action(id, "reset", bad))
                .unwrap_err(),
            SessionError::InvalidContext
        );
    }
    let submit = |row| action(id, "submit", json!({"rows":[{"id":row}],"type":"work"}));
    let mut wrong = submit(17);
    if let Event::Action {
        source_component_id,
        ..
    } = &mut wrong
    {
        *source_component_id = "other".into();
    }
    assert_eq!(
        session.dispatch_event(wrong).unwrap_err(),
        SessionError::WrongSource
    );
    let batch = session.dispatch_event(submit(17)).unwrap();
    assert_eq!(
        changes(&batch),
        [
            ("/status", &json!("1 rows")),
            ("/rows", &json!([{"id":17}])),
            ("/type", &json!("work"))
        ]
    );
    let ctx = app.read(|a| a.retained.clone().unwrap());
    assert_eq!(ctx.read(|m| m.rows.len()), 1);
    assert!(
        session
            .dispatch_event(Event::Wake)
            .unwrap()
            .messages
            .is_empty()
    );
    assert_eq!(CLONES.load(Ordering::Relaxed), 0);
    let reset = session
        .dispatch_event(action(id, "reset", json!({})))
        .unwrap();
    assert_eq!(changes(&reset), [("/status", &json!(""))]);
    assert_eq!(CLONES.load(Ordering::Relaxed), 1);
    assert!(
        session
            .dispatch_event(action(id, "reset", json!({})))
            .unwrap()
            .messages
            .is_empty()
    );
    assert_eq!(SERIALIZATIONS.load(Ordering::Relaxed), 1);
    assert_eq!(
        session.dispatch_event(submit(0)).unwrap_err(),
        SessionError::InvalidPatch
    );
    assert_eq!(
        session.dispatch_event(Event::Wake).unwrap_err(),
        SessionError::Closed
    );
}

#[test]
fn lifecycle_and_contexts_are_scoped() {
    // Two sessions on the test thread must not share startup or lifecycle state.
    let (mut session, app, id) = open();
    let (_other_session, other, _) = open();
    let stale = app.read(|a| a.retained.clone().unwrap());
    for foreground in [true, false, false] {
        assert!(
            session
                .dispatch_event(Event::Lifecycle { foreground })
                .unwrap()
                .messages
                .is_empty()
        );
    }
    let returned = session
        .dispatch_event(Event::Lifecycle { foreground: true })
        .unwrap();
    assert_eq!(changes(&returned), [("/status", &json!("return 1"))]);
    session
        .dispatch_event(Event::Attached {
            page_instance_id: id,
        })
        .unwrap();
    assert_eq!(app.read(|a| a.visits), 1);
    assert_eq!(
        app.read(|a| a.transitions.clone()),
        [Lifecycle::Backgrounded, Lifecycle::Foregrounded]
    );
    assert!(other.read(|a| a.transitions.is_empty()));
    let next = session
        .dispatch_event(Event::Navigate {
            path: "/".into(),
            mode: NavigationMode::Push,
        })
        .unwrap();
    let next_id = next.mount.unwrap().page_instance_id.unwrap();
    assert_ne!(id, next_id);
    session
        .dispatch_event(Event::Attached {
            page_instance_id: next_id,
        })
        .unwrap();
    stale.app_mut(|_| panic!("retired page edited the app"));
    stale.local_mut(|_| panic!("retired page edited local state"));
    stale.update(|_| panic!("retired page edited its model"));
    assert_eq!(app.read(|a| a.visits), 2);
    assert_eq!(other.read(|a| a.visits), 1);
    session.close();
    let last = app.read(|a| a.retained.clone().unwrap());
    last.app_mut(|_| panic!("closed session edited the app"));
}

#[test]
#[should_panic(expected = "already borrowed")]
fn nested_state_access_is_rejected() {
    // Cloning a context cannot bypass the synchronous borrow guard.
    let (_session, app, _) = open();
    let ctx = app.read(|a| a.retained.clone().unwrap());
    ctx.read(|_| ctx.clone().local(|_| ()));
}
