//! Exercise the shared wire codec and the owner-thread task loop without a host.

mod common;
use common::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    task::{Poll, Waker},
    thread,
};
use tertium_session::{
    Event, HostValue, Lifecycle, PageContext, RequestKind, RouteSpec, SessionError,
    TertiumAppSession,
};

fn open(spec: RouteSpec) -> TertiumAppSession {
    // These tests drive host completions explicitly. No wake should be necessary.
    TertiumAppSession::open_routed(
        vec![spec],
        None,
        None,
        Arc::new(|| panic!("unexpected wake")),
    )
    .unwrap()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    reference: String,
}

#[test]
fn shared_form_wire_contract() {
    // Emulate the generated adapter with a minimal checked screen. The session
    // rejects createSurface.dataModel, so the renderer fixture cannot stand in.
    const DOCUMENT: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"shared_form","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Text","text":"shared form"}]}}"#;
    let mut spec = route("/", |_| Ok(()));
    spec.surface_id = "shared_form";
    spec.surface_json = DOCUMENT;
    spec.configure = Box::new(|s, _| {
        let status = Rc::new(Cell::new(None));
        let dirty = status.clone();
        s.set_model(
            || Ok(json!({"reference":"","status":""})),
            move || {
                Ok(dirty
                    .take()
                    .into_iter()
                    .map(|text: &str| ("/status".into(), json!(text)))
                    .collect())
            },
        )?;
        s.register_async::<Check>("check_reference", "submit", move |_, data| {
            let status = status.clone();
            Box::pin(async move {
                status.set(Some(if data.reference.len() < 3 {
                    "Enter at least three characters."
                } else {
                    "Code accepted."
                }));
            })
        })
    });
    let mut s = open(spec);
    s.set_session_id(7).unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/session/form-cases.json")).unwrap();
    for case in cases {
        let result = s.dispatch_json(&case["event"].to_string());
        if case["rejected"] == true {
            assert_eq!(result, Err(SessionError::WrongSource));
        } else {
            let mut expected = case["batch"].clone();
            if expected.get("mount").is_some() {
                expected["messages"]
                    .as_array_mut()
                    .unwrap()
                    .insert(0, serde_json::from_str(DOCUMENT).unwrap());
            }
            assert_eq!(
                serde_json::from_str::<Value>(&result.unwrap()).unwrap(),
                expected
            );
        }
    }
}

#[test]
fn windows_peer_actions_reach_only_the_mounted_handlers() {
    // The windowless Windows queue test checks its actual output against this same wire fixture.
    let events: Vec<Value> =
        serde_json::from_str(include_str!("../../../tests/session/windows-actions.json")).unwrap();
    let received = Rc::new(RefCell::new(Vec::new()));
    let actions = received.clone();
    let mut s = open(route("/", move |s| {
        for (name, source) in [("inspect", "grid"), ("dismiss", "sheet")] {
            let actions = actions.clone();
            s.register_async::<Value>(name, source, move |_, context| {
                let actions = actions.clone();
                Box::pin(async move { actions.borrow_mut().push((name, context)) })
            })?;
        }
        Ok(())
    }));
    startup(&mut s, Some("/"));
    attach(&mut s, 1);
    for (field, invalid, error) in [
        ("pageInstanceId", json!(2), SessionError::WrongPage),
        ("surfaceId", json!("other"), SessionError::WrongSurface),
        (
            "sourceComponentId",
            json!("sheet"),
            SessionError::WrongSource,
        ),
        ("name", json!("other"), SessionError::UnknownAction),
    ] {
        let mut event = events[0].clone();
        event[field] = invalid;
        assert_eq!(s.dispatch_json(&event.to_string()), Err(error));
    }
    for event in events {
        dispatch(&mut s, event);
    }
    assert_eq!(
        received.borrow().as_slice(),
        [
            ("inspect", json!({"row_id":"alpha"})),
            ("inspect", json!({"row_id":"beta"})),
            ("dismiss", json!({})),
        ]
    );
}

#[test]
fn disclosed_media_hosts_reach_the_batch_once() {
    // The controller discloses hosts where its own fetches learn them; the
    // session ships them in the batch that follows and never repeats them.
    let mut s = open(route("/", |s| {
        s.register_async::<Value>("reveal", "button", |ctx, _| {
            Box::pin(async move { ctx.disclose_media_hosts(["api.weather.gov"]) })
        })
    }));
    startup(&mut s, Some("/"));
    attach(&mut s, 1);
    let mut event = action(1);
    event["name"] = json!("reveal");
    let batch = dispatch(&mut s, event);
    assert_eq!(batch["mediaHosts"], json!(["api.weather.gov"]));
    // A batch without a new disclosure omits the field entirely.
    let batch = dispatch(&mut s, json!({"kind":"wake"}));
    assert!(batch.get("mediaHosts").is_none(), "{batch}");
}

#[test]
fn malformed_events_do_not_invoke_handlers_or_consume_sequence() {
    // Even a valid payload must fail before decoding if the source is wrong.
    let mut s = open(route("/", |s| {
        s.register_async::<Check>("submit", "button", |_, _| panic!("invalid action"))
    }));
    startup(&mut s, Some("/"));
    attach(&mut s, 1);
    let mut wrong = action(1);
    wrong["sourceComponentId"] = json!("other");
    let mut bad = action(1);
    bad["context"] = json!({"reference":32});
    for event in [
        wrong,
        bad,
        action(2),
        json!({"kind":"attached","pageInstanceId":1,"extra":true}),
        json!({"kind":"tick"}),
        json!({"kind":"wake","extra":true}),
    ] {
        let error = s.dispatch_json(&event.to_string()).unwrap_err();
        assert!(!error.is_fatal());
    }
    assert_eq!(s.dispatch_event(Event::Wake).unwrap().sequence, 3);
}

#[test]
fn result_validation_is_atomic_and_stale_work_is_empty() {
    // A wrong family must not remove the slot needed by the next valid result.
    let mut s = open(route("/", |s| {
        s.register_load(|ctx| {
            Box::pin(async move {
                assert_eq!(
                    ctx.request(RequestKind::StorageGet {
                        key: "locale".into()
                    })
                    .await,
                    Ok(HostValue::Missing)
                );
                ctx.set_language_tag("fr".into());
                assert_eq!(
                    ctx.request(RequestKind::Delay { ms: 1 }).await,
                    Ok(HostValue::Unit)
                );
            })
        })
    }));
    let id = s.session_id();
    startup(&mut s, Some("/"));
    assert_eq!(attach(&mut s, 1)["requests"][0]["requestId"], 1);
    assert_eq!(attach(&mut s, 1)["requests"], json!([]));
    let mut result = json!({"kind":"result","sessionId":id,"pageInstanceId":1,"requestId":1,"requestKind":"delay","outcome":{"kind":"ok"}});
    assert_eq!(
        s.dispatch_json(&result.to_string()),
        Err(SessionError::WrongRequest)
    );
    result["requestKind"] = json!("storageGet");
    assert_eq!(
        s.dispatch_json(&result.to_string()),
        Err(SessionError::WrongRequest)
    );
    result["outcome"] = json!({"kind":"ok","value":null});
    assert_eq!(
        s.dispatch_json(&result.to_string()),
        Err(SessionError::InvalidEvent)
    );
    result["outcome"] = json!({"kind":"missing"});
    let next = dispatch(&mut s, result.clone());
    assert_eq!(
        next,
        json!({"sessionId":id,"sequence":4,"languageTag":"fr","messages":[],"requests":[{"pageInstanceId":1,"requestId":2,"kind":"delay","ms":1}]})
    );
    assert_eq!(
        dispatch(&mut s, result.clone()),
        json!({"sessionId":id,"sequence":5,"messages":[],"requests":[]})
    );
    dispatch(&mut s, json!({"kind":"navigate","path":"/","mode":"push"}));
    assert_eq!(attach(&mut s, 2)["requests"][0]["requestId"], 3);
    result["requestId"] = json!(2);
    assert_eq!(
        dispatch(&mut s, result),
        json!({"sessionId":id,"sequence":8,"messages":[],"requests":[]})
    );
}

#[test]
fn lifecycle_is_session_scoped_and_app_runs_before_page() {
    // Start with no attached page. Only a later real return may start the page hook.
    let log = Rc::new(RefCell::new(Vec::new()));
    let app = log.clone();
    let page = log.clone();
    let spec = route("/", move |s| {
        let load = page.clone();
        s.register_load(move |_| {
            load.borrow_mut().push("load");
            Box::pin(async {})
        })?;
        let foreground = page.clone();
        s.register_foreground(move |_| {
            foreground.borrow_mut().push("page");
            Box::pin(async {})
        })
    });
    let hook = move |event| {
        app.borrow_mut().push(match event {
            Lifecycle::Foregrounded => "active",
            Lifecycle::Backgrounded => "inactive",
        })
    };
    let mut s =
        TertiumAppSession::open_routed(vec![spec], None, Some(Box::new(hook)), Arc::new(|| {}))
            .unwrap();
    startup(&mut s, Some("/"));
    for foreground in [false, true] {
        s.dispatch_event(Event::Lifecycle { foreground }).unwrap();
    }
    attach(&mut s, 1);
    for foreground in [true, false, false, true] {
        let batch = s.dispatch_event(Event::Lifecycle { foreground }).unwrap();
        assert!(batch.mount.is_none() && batch.messages.is_empty());
    }
    attach(&mut s, 1);
    assert_eq!(
        &*log.borrow(),
        &["inactive", "active", "load", "inactive", "active", "page"]
    );
}

struct Guard(PageContext);
impl Drop for Guard {
    fn drop(&mut self) {
        // A cancelled future must not retain mutation rights during teardown.
        assert!(!self.0.is_active());
    }
}

#[test]
fn worker_wakes_coalesce_and_closed_sessions_ignore_workers() {
    // The only data sent across threads is a waker and an owned readiness flag.
    let (send, recv) = mpsc::channel::<Waker>();
    let ready = Arc::new(AtomicBool::new(false));
    let flag = ready.clone();
    let spec = route("/", move |s| {
        let send = send.clone();
        let flag = flag.clone();
        s.register_load(move |ctx| {
            let send = send.clone();
            let flag = flag.clone();
            Box::pin(async move {
                poll_fn(|cx| {
                    if flag.load(Ordering::Acquire) {
                        return Poll::Ready(());
                    }
                    send.send(cx.waker().clone()).unwrap();
                    Poll::Pending
                })
                .await;
                ctx.set_language_tag("es".into());
            })
        })
    });
    let (post, queue) = mpsc::channel();
    let mut s = TertiumAppSession::open_routed(
        vec![spec],
        None,
        None,
        Arc::new(move || post.send(()).unwrap()),
    )
    .unwrap();
    startup(&mut s, Some("/"));
    attach(&mut s, 1);
    let worker = recv.try_recv().unwrap();
    let late = worker.clone();
    thread::spawn(move || {
        ready.store(true, Ordering::Release);
        worker.wake_by_ref();
        worker.wake();
    })
    .join()
    .unwrap();
    queue.try_recv().unwrap();
    assert!(queue.try_recv().is_err());
    assert_eq!(
        s.dispatch_event(Event::Wake)
            .unwrap()
            .language_tag
            .as_deref(),
        Some("es")
    );
    s.close();
    thread::spawn(move || late.wake()).join().unwrap();
    assert!(queue.try_recv().is_err());
    assert_eq!(
        s.dispatch_event(Event::Wake).unwrap_err(),
        SessionError::Closed
    );
}

#[test]
fn self_wake_yields_to_actions_and_navigation_cancels_before_poll() {
    // Poll at most once per turn and schedule another pass even from a wake turn.
    let count = Rc::new(Cell::new(0));
    let polls = count.clone();
    let spec = route("/", move |s| {
        let polls = polls.clone();
        s.register_load(move |ctx| {
            let guard = Guard(ctx);
            let polls = polls.clone();
            Box::pin(poll_fn(move |cx| {
                assert!(guard.0.is_active());
                polls.set(polls.get() + 1);
                cx.waker().wake_by_ref();
                Poll::Pending
            }))
        })?;
        s.register_async::<Value>("submit", "button", |ctx, _| {
            Box::pin(async move { ctx.set_language_tag("de".into()) })
        })
    });
    let posts = Arc::new(AtomicUsize::new(0));
    let notify = posts.clone();
    let mut s = TertiumAppSession::open_routed(
        vec![spec],
        None,
        None,
        Arc::new(move || {
            notify.fetch_add(1, Ordering::Relaxed);
        }),
    )
    .unwrap();
    startup(&mut s, Some("/"));
    attach(&mut s, 1);
    assert_eq!(count.get(), 1);
    s.dispatch_event(Event::Wake).unwrap();
    assert_eq!(posts.load(Ordering::Relaxed), 2);
    assert_eq!(dispatch(&mut s, action(1))["languageTag"], "de");
    assert_eq!(count.get(), 3);
    dispatch(
        &mut s,
        json!({"kind":"navigate","path":"/","mode":"replace"}),
    );
    s.dispatch_event(Event::Wake).unwrap();
    assert_eq!(count.get(), 3);
    attach(&mut s, 2);
    s.close();
}

#[test]
fn failed_serialization_ends_session_without_a_partial_response() {
    // Root replacement after mount is invalid even if a prior field was valid.
    let mut spec = route("/", |_| Ok(()));
    spec.configure = Box::new(|s, _| {
        s.set_model(
            || Ok(json!({})),
            || Ok(vec![("/status".into(), json!(1)), ("/".into(), json!({}))]),
        )
    });
    let mut s = open(spec);
    startup(&mut s, Some("/"));
    let error = s
        .dispatch_event(Event::Attached {
            page_instance_id: 1,
        })
        .unwrap_err();
    assert!(error.is_fatal());
    assert_eq!(
        s.dispatch_event(Event::Wake).unwrap_err(),
        SessionError::Closed
    );
}
