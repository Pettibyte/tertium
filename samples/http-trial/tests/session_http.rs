//! Verify native HTTP completion through the real session scheduler, outside the size probe.
#![cfg(all(feature = "http", not(target_arch = "wasm32")))]

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};
use tertium_session::{AccessDecision, Event, RouteSpec, TertiumAppSession};

#[test]
fn http_completion_wakes_the_attached_page_without_input() {
    // Hold the response until the session has polled the load future and returned.
    const LIMIT: Duration = Duration::from_secs(5);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/language", listener.local_addr().unwrap());
    let (release, gate) = mpsc::channel();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket.set_read_timeout(Some(LIMIT)).unwrap();
        let mut lines = BufReader::new(&socket).lines();
        assert_eq!(lines.next().unwrap().unwrap(), "GET /language HTTP/1.1");
        while !lines.next().unwrap().unwrap().is_empty() {}
        gate.recv_timeout(LIMIT).unwrap();
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nes")
            .unwrap();
    });

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let io = runtime.handle().clone();
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(LIMIT)
        .build()
        .unwrap();
    let route = RouteSpec {
        pattern: "/",
        sign_in: false,
        surface_id: "trial",
        surface_json: r#"{"version":"1.0","createSurface":{"surfaceId":"trial"}}"#,
        access: Box::new(|_| Ok(AccessDecision::Allow)),
        configure: Box::new(move |session, _| {
            session.set_model(|| Ok(serde_json::json!({})), || Ok(vec![]))?;
            let io = io.clone();
            let client = client.clone();
            let url = url.clone();
            session.register_load(move |ctx| {
                // Only the request runs on Tokio. Await its JoinHandle with the session waker.
                let request = client.get(&url);
                let io = io.clone();
                Box::pin(async move {
                    let body = io
                        .spawn(
                            async move { request.send().await?.error_for_status()?.text().await },
                        )
                        .await
                        .unwrap()
                        .unwrap();
                    ctx.set_language_tag(body);
                })
            })
        }),
    };
    let (post, queue) = mpsc::channel();
    let mut session = TertiumAppSession::open_routed(
        vec![route],
        None,
        None,
        Arc::new(move || post.send(()).unwrap()),
    )
    .unwrap();
    let startup = session
        .dispatch_event(Event::Startup {
            path: Some("/".into()),
            foreground: true,
        })
        .unwrap();
    let page_instance_id = startup.mount.unwrap().page_instance_id.unwrap();
    let attached = session
        .dispatch_event(Event::Attached { page_instance_id })
        .unwrap();
    assert!(attached.language_tag.is_none());
    assert!(queue.try_recv().is_err());
    release.send(()).unwrap();

    // No timer, action, lifecycle event, or speculative polling drives the next turn.
    queue.recv_timeout(LIMIT).expect("missing session wake");
    let batch = session.dispatch_event(Event::Wake).unwrap();
    assert_eq!(batch.language_tag.as_deref(), Some("es"));
    server.join().unwrap();
}
