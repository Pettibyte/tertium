//! A driven session and fake host storage for the sample's session tests.
//!
//! The harness opens the compiled session the CLI generated, answers every
//! storage request from an in-memory map, and folds model updates into one
//! JSON snapshot so tests assert on what the renderer would see. Run
//! `ttm check` before `cargo test`: the checked registry must exist.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tertium_session::TertiumAppSession;

/// How long a settle waits for a native network wake before calling the page
/// idle. The fixture server answers in milliseconds; the budget is headroom.
const WAKE_BUDGET: Duration = Duration::from_millis(100);

/// Safety cap so a misbehaving flow cannot spin forever in a test.
const MAX_SETTLE_TURNS: usize = 1_000;

/// The fake host storage. Keys and values are the raw JSON the session uses;
/// namespacing belongs to the platform hosts, which these tests replace.
#[derive(Default)]
pub struct FakeHost {
    /// Stored values, keyed by the app's storage keys.
    pub values: Mutex<BTreeMap<String, String>>,
    /// When set, every read fails with this outcome.
    pub fail_reads: Mutex<bool>,
    /// When set, every write fails with this outcome.
    pub fail_writes: Mutex<bool>,
    /// Fail removal of one key so a test can check partial cleanup.
    pub fail_remove: Mutex<Option<String>>,
}

impl FakeHost {
    /// Store a raw value, as if a previous session had written it.
    pub fn seed(&self, key: &str, value: &str) {
        self.values.lock().unwrap().insert(key.to_owned(), value.to_owned());
    }

    /// Read back one stored value.
    pub fn stored(&self, key: &str) -> Option<String> {
        self.values.lock().unwrap().get(key).cloned()
    }

    /// Answer one storage request from the fake store.
    pub fn complete(&self, request: &Value) -> Value {
        match request["kind"].as_str().unwrap_or_default() {
            "storageGet" => {
                if *self.fail_reads.lock().unwrap() {
                    return json!({"kind":"error","code":"unavailable"});
                }
                match self.values.lock().unwrap().get(request["key"].as_str().unwrap()) {
                    Some(text) => json!({"kind":"ok","value":text}),
                    None => json!({"kind":"missing"}),
                }
            }
            "storageSet" => {
                if *self.fail_writes.lock().unwrap() {
                    return json!({"kind":"error","code":"quota"});
                }
                self.values.lock().unwrap().insert(
                    request["key"].as_str().unwrap().to_owned(),
                    request["value"].as_str().unwrap().to_owned(),
                );
                json!({"kind":"ok"})
            }
            "storageRemove" => {
                let key = request["key"].as_str().unwrap();
                if self.fail_remove.lock().unwrap().as_deref() == Some(key) {
                    return json!({"kind":"error","code":"unavailable"});
                }
                self.values.lock().unwrap().remove(key);
                json!({"kind":"ok"})
            }
            // The sheet's draft reset spans two turns through a host delay.
            "delay" => json!({"kind":"ok"}),
            other => panic!("unexpected request kind {other}"),
        }
    }
}

/// One driven app session with its fake host and a folded model snapshot.
pub struct Harness {
    pub session: TertiumAppSession,
    pub host: Arc<FakeHost>,
    /// Every model update so far, folded into one JSON snapshot.
    pub model: Value,
    /// The live page instance ID, set by the first mount.
    pub page: u32,
    /// The last session appearance applied during startup, if any.
    pub theme: Option<String>,
    /// The last drawer label batch applied, if any.
    pub drawer_labels: Option<Value>,
    /// Wakes from native tasks that finished outside a dispatch.
    wakes: std::sync::mpsc::Receiver<()>,
    /// True when the driven pages may spawn native network tasks.
    async_wakes: bool,
}

impl Harness {
    /// Open the generated app at a path over a fresh host and settle startup.
    pub fn new(path: Option<&str>) -> Self {
        Self::open(path, Arc::new(FakeHost::default()), false)
    }

    /// Open a session over an existing fake host.
    pub fn with_host(path: Option<&str>, host: Arc<FakeHost>) -> Self {
        Self::open(path, host, false)
    }

    /// Open a session whose driven pages may spawn native network tasks.
    /// The Location page uses this: its refresh awaits tokio joins.
    pub fn async_with_host(path: Option<&str>, host: Arc<FakeHost>) -> Self {
        Self::open(path, host, true)
    }

    /// Open a session whose storage reads always fail.
    pub fn with_failing_reads(path: Option<&str>) -> Self {
        let host = Arc::new(FakeHost::default());
        *host.fail_reads.lock().unwrap() = true;
        Self::open(path, host, false)
    }

    fn open(path: Option<&str>, host: Arc<FakeHost>, async_wakes: bool) -> Self {
        let (post, wakes) = std::sync::mpsc::channel::<()>();
        let mut session = crate::__tertium_open_compiled_session(Arc::new(move || {
            // A native task finished; the session needs another turn.
            let _ = post.send(());
        }))
        .expect("session opens");
        session.set_session_id(1).expect("session ID");
        let mut harness = Self {
            session,
            host,
            model: Value::Null,
            page: 0,
            theme: None,
            drawer_labels: None,
            wakes,
            async_wakes,
        };
        let batch = harness.dispatch(json!({"kind":"startup","path":path,"foreground":true}));
        harness.settle(batch);
        // The host attaches the first view, and `load` runs on attachment.
        if harness.page != 0 {
            let batch = harness
                .dispatch(json!({"kind":"attached","pageInstanceId":harness.page}));
            harness.settle(batch);
        }
        harness
    }

    /// Dispatch one wire event and finish any host work it starts.
    pub fn act(&mut self, event: Value) -> Value {
        let batch = self.dispatch(event);
        self.settle(batch)
    }

    pub fn dispatch(&mut self, event: Value) -> Value {
        let wire = self
            .session
            .dispatch_json(&event.to_string())
            .unwrap_or_else(|error| panic!("event {event} rejected: {error}"));
        let batch = serde_json::from_str(&wire).expect("batch decodes");
        // Every batch folds, including the intermediate ones the settle loop
        // dispatches while completing host requests or draining wakes.
        self.fold(&batch);
        batch
    }

    /// Complete every host request until the session has no more work.
    /// Returns the final batch; every batch on the way was folded by
    /// `dispatch`. Run `ttm check` before `cargo test`.
    pub fn settle(&mut self, batch: Value) -> Value {
        self.settle_inner(batch)
    }

    fn settle_inner(&mut self, mut batch: Value) -> Value {
        for _ in 0..MAX_SETTLE_TURNS {
            // The mount may arrive in an intermediate batch while work continues.
            if let Some(page) = batch["mount"]["pageInstanceId"].as_u64() {
                self.page = page as u32;
            }
            if let Some(mode) = batch["themeMode"].as_str() {
                self.theme = Some(mode.to_owned());
            }
            if let Some(labels) = batch.get("drawerLabels") {
                self.drawer_labels = Some(labels.clone());
            }
            let requests = batch["requests"].as_array().cloned().unwrap_or_default();
            if !requests.is_empty() {
                for request in requests {
                    let outcome = self.host.complete(&request);
                    let result = json!({
                        "kind": "result",
                        "sessionId": batch["sessionId"],
                        "pageInstanceId": request["pageInstanceId"],
                        "requestId": request["requestId"],
                        "requestKind": request["kind"],
                        "outcome": outcome,
                    });
                    batch = self.dispatch(result);
                }
                continue;
            }
            // Drain wakes that already arrived while host work ran.
            if self.wakes.try_recv().is_ok() {
                batch = self.dispatch(json!({"kind": "wake"}));
                continue;
            }
            if !self.async_wakes {
                // These pages never spawn native tasks; there is nothing to wait for.
                return batch;
            }
            // The page future may still be waiting on a native network task.
            // Give a pending task a bounded chance to finish before calling
            // the page idle.
            match self.wakes.recv_timeout(WAKE_BUDGET) {
                Ok(()) => {
                    batch = self.dispatch(json!({"kind": "wake"}));
                }
                // Nothing arrived: the page has no pending native work.
                Err(_) => return batch,
            }
        }
        panic!("the session did not settle within {MAX_SETTLE_TURNS} turns");
    }

    /// Apply one batch's data updates to the model snapshot.
    fn fold(&mut self, batch: &Value) {
        for message in batch["messages"].as_array().unwrap_or(&Vec::new()) {
            let Some(update) = message.get("updateDataModel") else { continue };
            let path = update["path"].as_str().expect("update path");
            let value = update["value"].clone();
            if path == "/" {
                self.model = value;
            } else {
                // Only flat field paths appear in this app's updates.
                let key = path.trim_start_matches('/');
                if self.model.is_null() {
                    self.model = json!({});
                }
                self.model[key] = value;
            }
        }
    }

    /// One page action with the source component the screen registers.
    pub fn action(&mut self, surface: &str, name: &str, source: &str, context: Value) -> Value {
        self.act(json!({
            "kind": "action",
            "pageInstanceId": self.page,
            "name": name,
            "surfaceId": surface,
            "sourceComponentId": source,
            "context": context,
        }))
    }
}