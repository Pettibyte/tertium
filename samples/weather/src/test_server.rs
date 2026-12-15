//! A local fixture server for the offline session tests.
//!
//! One process-wide instance answers the NWS paths from the bundled fixture
//! files, records every request path for assertions, and sends a freshness
//! header so cached sections stay fresh across a simulated restart. The
//! server never leaves the test build; production builds use `nws::source`.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{Arc, Mutex, OnceLock},
    thread,
};

/// One request path mapped to its fixture file, relative to `fixtures/nws`.
/// Observation requests are built from the station ID, not from a points URL.
/// The `broken` location answers its observation path with 404 because the
/// file is absent, which the client maps to a retryable failure.
static ROUTES: [(&str, &str); 20] = [
    ("/points/47.6062,-122.3321", "seattle/points.json"),
    ("/fixture/seattle/forecast", "seattle/forecast.json"),
    ("/fixture/seattle/stations", "seattle/stations.json"),
    ("/stations/KSEA/observations/latest", "seattle/observation.json"),
    ("/points/25.7617,-80.1918", "miami/points.json"),
    ("/fixture/miami/forecast", "miami/forecast.json"),
    ("/fixture/miami/stations", "miami/stations.json"),
    ("/stations/KMIA/observations/latest", "miami/observation.json"),
    ("/points/34.0522,-118.2437", "night/points.json"),
    ("/fixture/night/forecast", "night/forecast.json"),
    ("/fixture/night/stations", "night/stations.json"),
    ("/stations/KKLX/observations/latest", "night/observation.json"),
    ("/points/41.8781,-87.6298", "broken/points.json"),
    ("/fixture/broken/forecast", "broken/forecast.json"),
    ("/fixture/broken/stations", "broken/stations.json"),
    ("/stations/KORD/observations/latest", "broken/missing.json"),
    ("/points/36.1699,-115.1398", "unsaved/points.json"),
    ("/fixture/unsaved/forecast", "unsaved/forecast.json"),
    ("/fixture/unsaved/stations", "unsaved/stations.json"),
    ("/stations/KLAS/observations/latest", "unsaved/observation.json"),
];

/// The shared server: its base URL and the request log.
struct Server {
    base: String,
    requests: Mutex<Vec<String>>,
}

static SERVER: OnceLock<Arc<Server>> = OnceLock::new();

/// The base URL of the shared fixture server, started on first use.
pub fn base() -> &'static str {
    &SERVER.get_or_init(Server::start).base
}

/// The request paths the shared server has answered, in order.
pub fn requests() -> Vec<String> {
    SERVER
        .get()
        .map(|server| server.requests.lock().unwrap().clone())
        .unwrap_or_default()
}

/// Forget the request log between scripted phases.
pub fn clear() {
    if let Some(server) = SERVER.get() {
        server.requests.lock().unwrap().clear();
    }
}

impl Server {
    /// Bind an ephemeral port and serve connections until the process ends.
    fn start() -> Arc<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the fixture server binds");
        let base = format!(
            "http://{}",
            listener.local_addr().expect("the fixture port is known")
        );
        let server = Arc::new(Self { base: base.clone(), requests: Mutex::new(Vec::new()) });
        // The listener thread outlives every test; the process owns cleanup.
        let listener_owner = Arc::clone(&server);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let connection = Arc::clone(&listener_owner);
                thread::spawn(move || serve(stream, &connection, &ROUTES));
            }
        });
        server
    }
}

/// Answer one request from the fixture files, recording the path first.
fn serve(mut stream: TcpStream, server: &Server, routes: &[(&str, &str)]) {
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let path = line.split_whitespace().nth(1).unwrap_or_default().to_owned();
    server.requests.lock().unwrap().push(path.clone());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/nws");
    let body = routes
        .iter()
        .find(|(route, _)| *route == path)
        .and_then(|(_, file)| std::fs::read(root.join(file)).ok());
    let response = match body {
        Some(body) => format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: public, max-age=3600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes()
            .into_iter()
            .chain(body.into_iter())
            .collect::<Vec<u8>>(),
        // A valid empty list in an error response must not replace a cached observation.
        None if path == "/fixture/unavailable/stations" =>
            b"HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"features\":[]}".to_vec(),
        // An unmapped path or a missing file is a 404.
        None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
    };
    let _ = stream.write_all(&response);
}