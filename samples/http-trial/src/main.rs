//! Native trial host. A blocking dispatcher models a parked event loop, not a page poll.

use http_trial::{State, background, deliver, reset, start, state};
use std::{io, sync::mpsc, thread};

// Only owned data crosses the owner boundary.
enum Event {
    Command(String),
    Result(usize, u32, State),
    Exit,
}

#[cfg(feature = "http")]
mod transport {
    use super::*;
    use std::time::Duration;
    use tokio::{runtime::Runtime, task::JoinHandle};

    pub(super) struct Client {
        runtime: Runtime,
        http: reqwest::Client,
        jobs: [Option<JoinHandle<()>>; 2],
    }

    impl Client {
        // Share the I/O driver and connection pool across both slots and all routes.
        pub(super) fn new() -> Self {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap();
            Self {
                runtime,
                http: reqwest::Client::builder().no_proxy().build().unwrap(),
                jobs: [None, None],
            }
        }

        // Do not detach the task on route replacement.
        pub(super) fn cancel(&mut self, slot: usize) {
            if let Some(job) = self.jobs[slot].take() {
                job.abort();
            }
        }

        // Count runtime tasks, including jobs still unwinding after abort.
        pub(super) fn active(&self) -> usize {
            self.runtime.metrics().num_alive_tasks()
        }

        // Return only a classified outcome, never a page pointer.
        pub(super) fn send(
            &mut self,
            slot: usize,
            tag: u32,
            url: &str,
            timeout: u64,
            tx: mpsc::Sender<Event>,
        ) {
            let request = self.http.get(url).timeout(Duration::from_millis(timeout));
            self.jobs[slot] = Some(self.runtime.spawn(async move {
                let response =
                    async { request.send().await?.error_for_status()?.text().await }.await;
                let result = match response {
                    Ok(body) if body == "ok" => State::Success,
                    Err(error) if error.is_timeout() => State::Timeout,
                    _ => State::Failed,
                };
                let _ = tx.send(Event::Result(slot, tag, result));
            }));
        }
    }
}

#[cfg(not(feature = "http"))]
mod transport {
    use super::*;
    pub(super) struct Client;
    impl Client {
        // The baseline has no runtime.
        pub(super) fn new() -> Self {
            Self
        }
        // No I/O to cancel.
        pub(super) fn cancel(&mut self, _: usize) {}
        // No worker tasks.
        pub(super) fn active(&self) -> usize {
            0
        }
        // Preserve the same deferred owner delivery without HTTP.
        pub(super) fn send(
            &mut self,
            slot: usize,
            tag: u32,
            _: &str,
            _: u64,
            tx: mpsc::Sender<Event>,
        ) {
            tx.send(Event::Result(slot, tag, State::Success)).unwrap();
        }
    }
}

// The input thread stands in for platform input. It never polls the session.
fn main() {
    let mut client = transport::Client::new();
    let (tx, rx) = mpsc::channel();
    let input = tx.clone();
    thread::spawn(move || {
        for line in io::stdin().lines() {
            input.send(Event::Command(line.unwrap())).unwrap();
        }
        input.send(Event::Exit).unwrap();
    });
    println!("ready");
    for event in rx {
        match event {
            Event::Exit => break,
            Event::Result(slot, tag, result) => deliver(slot, tag, result),
            Event::Command(line) => {
                let mut fields = line.split_whitespace();
                let op = fields.next().unwrap();
                let slot = fields.next().unwrap().parse().unwrap();
                let mut tag = 0;
                match op {
                    "open" | "close" => {
                        reset(slot, op == "close");
                        client.cancel(slot);
                    }
                    "start" => {
                        tag = start(slot);
                        client.send(
                            slot,
                            tag,
                            fields.next().unwrap(),
                            fields.next().unwrap().parse().unwrap(),
                            tx.clone(),
                        );
                    }
                    "late" => deliver(slot, fields.next().unwrap().parse().unwrap(), State::Failed),
                    "hide" | "show" => background(slot, op == "hide"),
                    "read" => (),
                    _ => panic!("unknown trial command"),
                }
                println!("{} {} {}", state(slot) as u32, client.active(), tag);
            }
        }
    }
}
