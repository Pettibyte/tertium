//! Bind the shared session codec to WASM. Only the browser owns JS callbacks.

use std::sync::Arc;
use tertium_session::{SessionError, TertiumAppSession};
use wasm_bindgen::prelude::*;

// The single-threaded Web target posts a browser task, not a microtask. Resolve
// the never-reused token on delivery so a queued wake cannot retain a session.
#[wasm_bindgen(inline_js = "
const callbacks = new Map();
let next = 1;
export function register(wake) {
    if (typeof wake !== 'function' || next > 0xffffffff) throw new Error('Invalid wake registration');
    const id = next++;
    callbacks.set(id, wake);
    return id;
}
export function post(id) { setTimeout(() => callbacks.get(id)?.(), 0); }
export function unregister(id) { callbacks.delete(id); }
export function randomId() {
    const id = new Uint32Array(1);
    do { crypto.getRandomValues(id); } while (!id[0]);
    return id[0];
}
")]
extern "C" {
    #[wasm_bindgen(catch)]
    fn register(wake: JsValue) -> Result<u32, JsValue>;
    fn post(id: u32);
    fn unregister(id: u32);
    #[wasm_bindgen(catch, js_name = randomId)]
    fn random_id() -> Result<u32, JsValue>;
}

// Bind the browser global, not an export from the inline wake module.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = console)]
    fn warn(message: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_namespace = console, js_name = error)]
    fn log_error(message: &str) -> Result<(), JsValue>;
}

// A replaced or unavailable console must not change the dispatch result.
fn report(error: &SessionError, id: Option<u32>) {
    error.report(id, |message| {
        let _ = if id.is_none() || error.is_fatal() {
            log_error(message)
        } else {
            warn(message)
        };
    });
}

/// An owned session and its browser wake registration. JS closes it before `free`.
#[wasm_bindgen]
pub struct WebAppSession {
    session: TertiumAppSession,
    registration: u32,
}

/// Register a deferred wake and open the generated application on this event loop.
pub fn open(
    wake: JsValue,
    create: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> Result<TertiumAppSession, SessionError>,
) -> Result<WebAppSession, String> {
    // The WASM module's counters restart on reload. Give each tab a fresh identity.
    let id = random_id().map_err(|_| "Cannot allocate a browser session ID")?;
    let registration = register(wake).map_err(|_| "Cannot register the session wake callback")?;
    let result = create(Arc::new(move || post(registration))).and_then(|mut session| {
        session.set_session_id(id)?;
        Ok(WebAppSession {
            session,
            registration,
        })
    });
    result.map_err(|error| {
        unregister(registration);
        report(&error, None);
        error.to_string()
    })
}

#[wasm_bindgen]
impl WebAppSession {
    /// Identify the session before the host accepts its first batch.
    pub fn session_id(&self) -> u32 {
        self.session.session_id()
    }

    /// Return one batch, `undefined` for a rejected input, or throw on a fatal fault.
    pub fn dispatch_event_json(&mut self, json: &str) -> Result<Option<String>, String> {
        match self.session.dispatch_json(json).inspect_err(|error| {
            report(error, Some(self.session.session_id()));
        }) {
            Ok(batch) => Ok(Some(batch)),
            Err(error) if !error.is_fatal() => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Invalidate queued browser callbacks before dropping the app's work.
    pub fn close(&mut self) {
        unregister(self.registration);
        self.session.close();
    }
}
