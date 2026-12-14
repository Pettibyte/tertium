//! Exercise the generated one-route app through the same messages as the hosts.
use serde_json::{Value, from_str, json};
use tertium::{SessionError, TertiumAppSession};

// Always use the real codec, including the initial attachment handshake.
fn send(session: &mut TertiumAppSession, event: Value) -> Result<Value, SessionError> {
    Ok(from_str(&session.dispatch_json(&event.to_string())?).unwrap())
}

fn open() -> (TertiumAppSession, Value) {
    // The initial Rust model replaces only the intake fixture's JSON seed.
    let mut session = crate::__tertium_open_compiled_session(std::sync::Arc::new(|| {})).unwrap();
    let batch = send(
        &mut session,
        json!({"kind":"startup","path":"/","foreground":true}),
    )
    .unwrap();
    let mut fixture: Value = from_str(include_str!("../fixtures/surface.json")).unwrap();
    let seed = fixture["createSurface"]
        .as_object_mut()
        .unwrap()
        .remove("dataModel")
        .unwrap();
    assert_eq!(batch["messages"][0], fixture);
    assert_eq!(batch["messages"][1]["updateDataModel"]["value"], seed);
    let id = &batch["mount"]["pageInstanceId"];
    send(&mut session, json!({"kind":"attached","pageInstanceId":id})).unwrap();
    let mut action =
        from_str::<Value>(include_str!("../fixtures/action.json")).unwrap()["action"].take();
    action.as_object_mut().unwrap().remove("timestamp");
    action["kind"] = json!("action");
    action["pageInstanceId"] = id.clone();
    (session, action)
}

#[test]
fn publishes_only_changed_status() {
    // Repeated equivalent errors do not send another update or touch the draft.
    let (mut session, mut action) = open();
    let error: Value = from_str(include_str!("../fixtures/validation-update.json")).unwrap();
    assert_eq!(
        send(&mut session, action.clone()).unwrap()["messages"],
        json!([error])
    );
    action["context"]["reference"] = json!(" AB ");
    assert_eq!(
        send(&mut session, action.clone()).unwrap()["messages"],
        json!([])
    );
    action["context"]["reference"] = json!("ABC");
    assert_eq!(
        send(&mut session, action).unwrap()["messages"],
        json!([{
            "version":"1.0","updateDataModel":{"surfaceId":"validation_form","path":"/status","value":"Code accepted."}
        }])
    );
}

#[test]
fn rejects_invalid_input_and_isolates_sessions() {
    // Input rejection is not a fatal session fault.
    let (mut session, action) = open();
    for (field, bad, error) in [
        ("context", json!({}), SessionError::InvalidContext),
        (
            "context",
            json!({"reference":123}),
            SessionError::InvalidContext,
        ),
        (
            "context",
            json!({"reference":"ABC","extra":true}),
            SessionError::InvalidContext,
        ),
        ("name", json!("unknown"), SessionError::UnknownAction),
        ("surfaceId", json!("other"), SessionError::WrongSurface),
        (
            "sourceComponentId",
            json!("reference"),
            SessionError::WrongSource,
        ),
    ] {
        let mut event = action.clone();
        event[field] = bad;
        assert_eq!(send(&mut session, event), Err(error));
    }
    let (mut other, other_action) = open();
    session.close();
    assert_eq!(send(&mut session, action), Err(SessionError::Closed));
    assert!(send(&mut other, other_action).is_ok());
}
