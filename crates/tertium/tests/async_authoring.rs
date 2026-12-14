//! Exercise generated async wiring by returning controlled host responses.

use tertium::{
    __private::AppState, RequestError, RouteSpec, SessionError, TertiumAppSession, Value, json,
};

use std::sync::atomic::{AtomicUsize, Ordering};
use tertium_session::{Batch, Event, Outcome, RequestKind, RequestTag};

type App = ();
static DEFAULTS: AtomicUsize = AtomicUsize::new(0);

mod controller {
    use tertium::{ActionContext, PageAccess, RequestError, StorageError, serde};

    #[derive(Clone, PartialEq, tertium::PageModel, serde::Serialize)]
    #[serde(crate = "tertium::serde")]
    struct Model {
        status: String,
    }

    impl Default for Model {
        fn default() -> Self {
            // Contract extraction must not instantiate application state.
            super::DEFAULTS.fetch_add(1, super::Ordering::Relaxed);
            Self {
                status: String::new(),
            }
        }
    }

    struct Page;

    #[tertium::page(access = PageAccess::Public, model = Model)]
    impl Page {
        async fn load(ctx: ActionContext<Model>) {
            // The first load reads the default model before waiting.
            assert!(ctx.read(|m| m.status.is_empty()));
            ctx.delay(25).await.unwrap();
            ctx.update(|m| m.status = "loaded".into());
        }

        async fn reset(ctx: ActionContext<Model>) {
            // A second action can run while load waits.
            ctx.update(|m| m.status = "reset".into());
        }

        async fn save(ctx: ActionContext<Model>, filter: String) {
            // Reject invalid values before making a host request.
            let storage = ctx.system().storage();
            assert!(matches!(
                storage.get::<String>("\n").await,
                Err(StorageError::InvalidKey)
            ));
            let invalid_json = std::collections::BTreeMap::from([(vec![1, 2], true)]);
            assert!(matches!(
                storage.set("filter", &invalid_json).await,
                Err(StorageError::Encode(_))
            ));
            let result = storage.set("filter", &filter).await;
            match result {
                Ok(()) => ctx.update(|m| m.status = "saved".into()),
                Err(StorageError::Request(RequestError::Quota)) => {
                    ctx.update(|m| m.status = "quota".into())
                }
                _ => panic!("unexpected storage result: {result:?}"),
            }
        }

        async fn restore(ctx: ActionContext<Model>) {
            // Missing, corrupt and unavailable storage are distinct outcomes.
            let storage = ctx.system().storage();
            let result = storage.get::<String>("filter").await;
            let text = match result {
                Ok(Some(value)) => value,
                Ok(None) => "missing".into(),
                Err(StorageError::Decode(_)) => "corrupt".into(),
                Err(StorageError::Request(RequestError::Unavailable)) => "unavailable".into(),
                _ => panic!("unexpected storage result: {result:?}"),
            };
            ctx.update(|m| m.status = text);
        }

        async fn remove(ctx: ActionContext<Model>) {
            // Publish only after host confirmation.
            ctx.system().storage().remove("filter").await.unwrap();
            ctx.update(|m| m.status = "removed".into());
        }
    }
}

fn action(page_instance_id: u32, name: &str, context: Value) -> Event {
    Event::Action {
        page_instance_id,
        name: name.into(),
        surface_id: "form".into(),
        source_component_id: name.into(),
        context,
    }
}

fn respond(
    session: &mut TertiumAppSession,
    batch: &Batch,
    request_kind: RequestTag,
    outcome: Outcome,
) -> Batch {
    assert_eq!(batch.requests.len(), 1);
    let request = &batch.requests[0];
    session
        .dispatch_event(Event::Result {
            session_id: batch.session_id,
            page_instance_id: request.page_instance_id,
            request_id: request.request_id,
            request_kind,
            outcome,
        })
        .unwrap()
}

#[test]
fn checks_seed_hook_async_payload_and_typed_storage() {
    assert_eq!(
        controller::__tertium_contract(),
        json!({
            "access": "public", "signIn": false, "accessHook": false,
            "model": {"status":"string"},
            "actions": {"reset":{}, "save":{"filter":"string"}, "restore":{}, "remove":{}},
        })
    );
    assert_eq!(DEFAULTS.load(Ordering::Relaxed), 0);
    // Use the same route adapters as a generated registry.
    let app = AppState::new(());
    let access = app.clone();
    let route = RouteSpec {
        pattern: "/",
        sign_in: false,
        surface_id: "form",
        surface_json: r#"{"version":"1.0","createSurface":{"surfaceId":"form"}}"#,
        access: Box::new(move |route| controller::__tertium_access(route, &access)),
        configure: Box::new(move |session, route| {
            controller::__tertium_configure_route(
                session,
                &[
                    ("reset", "reset"),
                    ("save", "save"),
                    ("restore", "restore"),
                    ("remove", "remove"),
                ],
                route,
                &app,
            )
        }),
    };
    let mut session =
        TertiumAppSession::open_routed(vec![route], None, None, std::sync::Arc::new(|| {}))
            .unwrap();
    let mount = session
        .dispatch_event(Event::Startup {
            path: Some("/".into()),
            foreground: true,
        })
        .unwrap();
    assert_eq!(
        mount.messages[1]["updateDataModel"]["value"],
        json!({"status":""})
    );
    assert_eq!(DEFAULTS.load(Ordering::Relaxed), 1);
    let id = mount.mount.unwrap().page_instance_id.unwrap();
    let load = session
        .dispatch_event(Event::Attached {
            page_instance_id: id,
        })
        .unwrap();
    assert!(matches!(
        load.requests[0].kind,
        RequestKind::Delay { ms: 25 }
    ));
    let reset = session
        .dispatch_event(action(id, "reset", json!({})))
        .unwrap();
    assert_eq!(reset.messages[0]["updateDataModel"]["value"], "reset");
    let loaded = respond(
        &mut session,
        &load,
        RequestTag::Delay,
        Outcome::Ok { value: None },
    );
    assert_eq!(loaded.messages[0]["updateDataModel"]["value"], "loaded");

    for payload in [
        json!({}),
        json!({"filter": 2}),
        json!({"filter":"pending","ctx":{}}),
        json!(["pending"]),
    ] {
        assert!(matches!(
            session.dispatch_event(action(id, "save", payload)),
            Err(SessionError::InvalidContext)
        ));
    }
    for (result, status) in [
        (Outcome::Ok { value: None }, "saved"),
        (
            Outcome::Error {
                code: RequestError::Quota,
            },
            "quota",
        ),
    ] {
        let save = session
            .dispatch_event(action(id, "save", json!({"filter":"pending"})))
            .unwrap();
        assert!(save.messages.is_empty());
        assert!(
            matches!(&save.requests[0].kind, RequestKind::StorageSet { key, value } if key == "filter" && value == "\"pending\"")
        );
        let saved = respond(&mut session, &save, RequestTag::StorageSet, result);
        assert_eq!(saved.messages[0]["updateDataModel"]["value"], status);
    }
    for (result, status) in [
        (
            Outcome::Ok {
                value: Some("\"pending\"".into()),
            },
            "pending",
        ),
        (
            Outcome::Ok {
                value: Some("bad JSON".into()),
            },
            "corrupt",
        ),
        (Outcome::Missing, "missing"),
        (
            Outcome::Error {
                code: RequestError::Unavailable,
            },
            "unavailable",
        ),
    ] {
        let restore = session
            .dispatch_event(action(id, "restore", json!({})))
            .unwrap();
        assert!(
            matches!(&restore.requests[0].kind, RequestKind::StorageGet { key } if key == "filter")
        );
        let restored = respond(&mut session, &restore, RequestTag::StorageGet, result);
        assert_eq!(restored.messages[0]["updateDataModel"]["value"], status);
    }
    let remove = session
        .dispatch_event(action(id, "remove", json!({})))
        .unwrap();
    assert!(
        matches!(&remove.requests[0].kind, RequestKind::StorageRemove { key } if key == "filter")
    );
    let removed = respond(
        &mut session,
        &remove,
        RequestTag::StorageRemove,
        Outcome::Ok { value: None },
    );
    assert_eq!(removed.messages[0]["updateDataModel"]["value"], "removed");
}
