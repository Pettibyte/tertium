//! Host-free helpers for the local session contract.

use serde_json::{Value, json};
use tertium_session::{AccessDecision, RouteSpec, SessionError, TertiumAppSession};

/// Supply a checked surface and a fresh model; tests select the handlers.
pub fn route(
    pattern: &'static str,
    configure: impl Fn(&mut TertiumAppSession) -> Result<(), SessionError> + 'static,
) -> RouteSpec {
    RouteSpec {
        pattern,
        sign_in: false,
        surface_id: "form",
        surface_json: r#"{"version":"1.0","createSurface":{"surfaceId":"form"}}"#,
        access: Box::new(|_| Ok(AccessDecision::Allow)),
        configure: Box::new(move |session, _| {
            session.set_model(|| Ok(json!({"status":""})), || Ok(vec![]))?;
            configure(session)
        }),
    }
}

/// Use the same decoder and batch encoder as both platform bridges.
pub fn dispatch(session: &mut TertiumAppSession, event: Value) -> Value {
    let wire = session.dispatch_json(&event.to_string()).unwrap();
    serde_json::from_str(&wire).unwrap()
}

/// Start at an explicit path or ask the application for a saved route.
pub fn startup(session: &mut TertiumAppSession, path: Option<&str>) -> Value {
    dispatch(
        session,
        json!({"kind":"startup","path":path,"foreground":true}),
    )
}

/// Acknowledge the first successful view attachment, or a recreation.
pub fn attach(session: &mut TertiumAppSession, id: u32) -> Value {
    dispatch(session, json!({"kind":"attached","pageInstanceId":id}))
}

/// The renderer resolves the context before sending this action.
pub fn action(id: u32) -> Value {
    json!({"kind":"action","pageInstanceId":id,"name":"submit","surfaceId":"form","sourceComponentId":"button","context":{}})
}
