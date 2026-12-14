//! Synchronous history, policy checks and cancellation of startup work.

mod common;
use common::*;
use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc, sync::Arc};
use tertium_session::{
    AccessDecision, HostValue, RequestKind, Route, RouteTable, SessionError, StartupHook,
    TertiumAppSession,
};

const DETAIL: &str = "/approvals/[id]";
const TABLE: RouteTable = RouteTable::new(&["/", DETAIL, "/sign-in", "/approvals/new"]);

#[test]
fn matcher_prefers_literals_and_decodes_each_segment_once() {
    // Encoded slashes belong to the segment, not the route structure.
    for path in [
        "/",
        "/approvals/new",
        "/approvals/a%2Fb",
        "/approvals/%252F",
        "/approvals/%E9%9B%AA%3F%23",
    ] {
        assert_eq!(
            TABLE.match_path(path).unwrap().path().as_deref(),
            Some(path)
        );
    }
    assert_eq!(
        TABLE.match_path("/approvals/%6Eew").unwrap().pattern(),
        "/approvals/new"
    );
    assert_eq!(
        TABLE
            .match_path("/approvals/a%2Fb?q=ignored#also-ignored")
            .unwrap()
            .segments(),
        ["a/b"]
    );
    assert_eq!(
        TABLE.match_path("/approvals/%252F").unwrap().segments(),
        ["%2F"]
    );
    for path in [
        "/approvals",
        "/approvals/?id=1",
        "/approvals/a/b",
        "/approvals/%2",
        "/approvals/%GG",
        "/approvals/%FF",
        "/approvals/%2e%2e",
        "/unknown",
        "//",
    ] {
        assert!(
            TABLE.match_path(path).is_none(),
            "unexpected match for {path:?}"
        );
    }
    assert!(Route::new(DETAIL, ["".into()]).path().is_none());
}

fn session(saved: Option<StartupHook>) -> TertiumAppSession {
    // Each factory invocation owns independent authentication state.
    let signed_in = Rc::new(Cell::new(false));
    let user = signed_in.clone();
    let mut login = route("/sign-in", move |session| {
        let user = user.clone();
        session.register_async::<Value>("submit", "button", move |ctx, data| {
            let user = user.clone();
            Box::pin(async move {
                user.set(data["valid"] == true);
                ctx.resume_after_sign_in(Route::new("/", []));
            })
        })
    });
    login.sign_in = true;
    let mut detail = route(DETAIL, |_| Ok(()));
    detail.access = Box::new(move |route| {
        Ok(if route.segments()[0] == "denied" {
            AccessDecision::Forbidden
        } else if signed_in.get() {
            AccessDecision::Allow
        } else {
            AccessDecision::SignInRequired
        })
    });
    detail.configure = Box::new(|s, route| {
        let id = route.segments()[0].clone();
        s.set_model(move || Ok(json!({"id":id})), || Ok(vec![]))
    });
    TertiumAppSession::open_routed(
        vec![route("/", |_| Ok(())), login, detail],
        saved,
        None,
        Arc::new(|| {}),
    )
    .unwrap()
}

fn navigate(s: &mut TertiumAppSession, path: &str, mode: &str) -> Value {
    // One call must return both resolved history and committed mount.
    dispatch(s, json!({"kind":"navigate","path":path,"mode":mode}))
}

#[test]
fn latest_blocked_destination_is_rechecked_and_sessions_are_isolated() {
    // The first invalid sign-in must not bypass policy or lose the pending route.
    let mut a = session(None);
    let mut b = session(None);
    assert_ne!(a.session_id(), b.session_id());
    let first = startup(&mut a, Some("/approvals/a"));
    assert_eq!(
        first["history"],
        json!({"path":"/sign-in","mode":"replace"})
    );
    let next = navigate(&mut a, "/approvals/b", "push");
    assert_eq!(next["history"], json!({"path":"/sign-in","mode":"push"}));
    assert_eq!(next["mount"]["pageInstanceId"], 2);
    attach(&mut a, 2);
    assert!(dispatch(&mut a, action(2)).get("mount").is_none());
    let mut submit = action(2);
    submit["context"]["valid"] = json!(true);
    let resume = dispatch(&mut a, submit);
    assert_eq!(
        resume["history"],
        json!({"path":"/approvals/b","mode":"replace"})
    );
    assert_eq!(
        resume["messages"][1]["updateDataModel"]["value"],
        json!({"id":"b"})
    );
    assert_eq!(
        navigate(&mut a, "/approvals/a", "traverse")["history"],
        json!({"path":"/approvals/a","mode":"traverse"})
    );
    assert_eq!(
        startup(&mut b, Some("/approvals/a"))["history"]["path"],
        "/sign-in"
    );
    a.close();
    assert_eq!(
        startup(&mut session(None), Some("/approvals/b"))["history"]["path"],
        "/sign-in"
    );
}

#[test]
fn shell_states_hide_content_and_discard_abandoned_resume() {
    // No document, model, surface identifier or page identity for shell views.
    let mut s = session(None);
    startup(&mut s, Some("/approvals/a"));
    for (path, state) in [("/approvals/denied", "forbidden"), ("/missing", "notFound")] {
        let shell = navigate(&mut s, path, "push");
        assert_eq!(shell["mount"], json!({"state":state}));
        assert_eq!(shell["messages"], json!([]));
        assert_eq!(
            s.dispatch_json(&action(1).to_string()),
            Err(SessionError::WrongPage)
        );
    }
    let sign_in = navigate(&mut s, "/sign-in", "traverse");
    let id = sign_in["mount"]["pageInstanceId"].as_u64().unwrap() as u32;
    attach(&mut s, id);
    assert_eq!(dispatch(&mut s, action(id))["history"]["path"], "/");
}

fn saved() -> StartupHook {
    // A saved location is untrusted; it still passes through policy.
    Box::new(|ctx| {
        Box::pin(async move {
            assert!(ctx.is_active());
            let value = ctx
                .request(RequestKind::StorageGet {
                    key: "saved".into(),
                })
                .await
                .unwrap();
            if let HostValue::Value(path) = value {
                TABLE.match_path(&path)
            } else {
                None
            }
        })
    })
}

#[test]
fn navigation_discards_same_turn_writes_and_dirty_fields() {
    // The old page queues a write before yielding. Neither it nor its dirty fields may escape.
    let mut first = route("/", |_| Ok(()));
    first.configure = Box::new(|s, _| {
        assert_eq!(
            s.dispatch_event(tertium_session::Event::Wake).unwrap_err(),
            SessionError::InvalidEvent
        );
        s.set_model(|| Ok(json!({})), || panic!("old page must not drain"))?;
        s.register_load(|ctx| {
            Box::pin(async move {
                ctx.navigate(
                    Route::new("/next", []),
                    tertium_session::NavigationMode::Push,
                );
                let _ = ctx
                    .request(RequestKind::StorageSet {
                        key: "abandoned".into(),
                        value: "old".into(),
                    })
                    .await;
                panic!("cancelled task resumed");
            })
        })
    });
    let next = route("/next", |s| {
        s.register_load(|ctx| {
            Box::pin(async move {
                let _ = ctx.request(RequestKind::Delay { ms: 1 }).await;
            })
        })
    });
    let mut s =
        TertiumAppSession::open_routed(vec![first, next], None, None, Arc::new(|| {})).unwrap();
    startup(&mut s, Some("/"));
    let mount = attach(&mut s, 1);
    assert_eq!(mount["history"], json!({"mode":"push","path":"/next"}));
    assert_eq!(mount["requests"], json!([]));
    assert_eq!(mount["messages"].as_array().unwrap().len(), 2);
    assert_eq!(attach(&mut s, 2)["requests"][0]["requestId"], 2);
}

#[test]
fn lifecycle_reaches_app_while_saved_route_is_pending() {
    // Startup has no surface. Its request stays live across transitions.
    let events = Rc::new(Cell::new(0));
    let counter = events.clone();
    let mut s = TertiumAppSession::open_routed(
        vec![route("/", |_| Ok(()))],
        Some(saved()),
        Some(Box::new(move |_| counter.set(counter.get() + 1))),
        Arc::new(|| {}),
    )
    .unwrap();
    let start = startup(&mut s, None);
    for foreground in [true, false, false, true] {
        let batch = dispatch(&mut s, json!({"kind":"lifecycle","foreground":foreground}));
        assert!(batch.get("mount").is_none());
        assert_eq!(batch["requests"], json!([]));
    }
    assert_eq!(events.get(), 2);
    let batch = dispatch(
        &mut s,
        json!({"kind":"result","sessionId":start["sessionId"],"pageInstanceId":0,"requestId":1,"requestKind":"storageGet","outcome":{"kind":"missing"}}),
    );
    assert_eq!(batch["mount"]["pageInstanceId"], 1);
}

#[test]
fn initialize_before_initial_or_late_link_and_preserve_shell_updates() {
    // The same initialization must complete for cold links and links received during storage.
    for late in [false, true] {
        let mut s = session(Some(saved())).with_initializer(|ctx| async move {
            ctx.request(RequestKind::StorageGet {
                key: "prefs".into(),
            })
            .await
            .unwrap();
            ctx.set_language_tag("es".into());
            ctx.set_theme_mode(tertium_session::ThemeMode::Dark);
            ctx.set_drawer_labels(tertium_session::DrawerLabels {
                open: "Abrir".into(),
                close: "Cerrar".into(),
                navigation: "Menú".into(),
                back: "Atrás".into(),
                entries: [("/".into(), "Inicio".into())].into(),
            });
        });
        let initial = startup(&mut s, (!late).then_some("/"));
        assert_eq!(initial["requests"][0]["key"], "prefs");
        assert!(initial.get("mount").is_none());
        if late {
            assert!(navigate(&mut s, "/", "push").get("mount").is_none());
        }
        let ready = dispatch(
            &mut s,
            json!({"kind":"result","sessionId":initial["sessionId"],
            "pageInstanceId":0,"requestId":1,"requestKind":"storageGet","outcome":{"kind":"missing"}}),
        );
        assert_eq!(ready["history"], json!({"path":"/","mode":"replace"}));
        assert_eq!(ready["languageTag"], "es");
        assert_eq!(ready["themeMode"], "dark");
        assert_eq!(ready["drawerLabels"]["entries"]["/"], "Inicio");
        assert_eq!(ready["requests"], json!([]));
        let next = navigate(&mut s, "/", "push");
        assert!(next.get("themeMode").is_none() && next.get("drawerLabels").is_none());
        assert_eq!(next["requests"], json!([]));
    }
}

#[test]
fn initialize_then_resolve_saved_route() {
    // Synchronous initialization must not leave the saved-route future waiting for a wake.
    let mut s = session(Some(saved())).with_initializer(|ctx| async move {
        ctx.set_theme_mode(tertium_session::ThemeMode::System);
    });
    let initial = startup(&mut s, None);
    assert_eq!(initial["themeMode"], "system");
    assert_eq!(initial["requests"][0]["key"], "saved");
    assert!(initial.get("mount").is_none());
}

#[test]
fn startup_precedence_and_cancelled_storage() {
    // Explicit paths skip startup storage, and a later link invalidates the wait.
    let mut explicit = session(Some(saved()));
    assert_eq!(startup(&mut explicit, Some("/"))["requests"], json!([]));
    for cancel in [false, true] {
        let mut s = session(Some(saved()));
        let first = startup(&mut s, None);
        assert_eq!(
            first["requests"],
            json!([{"pageInstanceId":0,"requestId":1,"kind":"storageGet","key":"saved"}])
        );
        assert!(first.get("mount").is_none());
        if cancel {
            navigate(&mut s, "/", "push");
        }
        let result = dispatch(
            &mut s,
            json!({"kind":"result","sessionId":first["sessionId"],"pageInstanceId":0,"requestId":1,"requestKind":"storageGet","outcome":{"kind":"ok","value":"/approvals/a"}}),
        );
        if cancel {
            assert!(result.get("mount").is_none());
        } else {
            assert_eq!(result["history"]["path"], "/sign-in");
        }
    }
}
