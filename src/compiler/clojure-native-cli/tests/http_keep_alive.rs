//! Persistent HTTP connections of the native provider (ADR-0025, #678).
//!
//! A compiled `cljn.pedestal.service` loop serves real loopback clients. Each
//! test checks one persistence rule from the client side: reuse, fairness,
//! closing requests, rejections, the per-connection request limit and descriptor
//! bounds, with and without `CLJN_GC_STRESS`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// A service that answers `path <path>` and, for `/fds`, its open descriptor count.
const SERVICE: &str = r#"(ns keepalive.core
  (:require [cljn.http.response :as resp]
            [cljn.pedestal.connector :as conn]
            [cljn.pedestal.service :as svc]))
(defn handler [req]
  (if (= (get req :path) "/fds")
    (resp/ok (str (count (list-dir "/proc/self/fd"))))
    (resp/ok (str "path " (get req :path)))))
(defn -main []
  (let [running (svc/start! (conn/create-connector handler) {:port 0})]
    (println (svc/server-port running))
    (flush)
    (svc/serve! running)))
(-main)"#;

/// A compiled server process listening on `port`; killed and cleaned up on drop.
struct Server {
    child: Child,
    port: u16,
    dir: PathBuf,
}

impl Server {
    /// Builds [`SERVICE`] into a private directory and starts it with `env`.
    fn start(name: &str, env: &[(&str, &str)]) -> Self {
        let dir =
            std::env::temp_dir().join(format!("cljn-keepalive-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.clj"), SERVICE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
            .arg("build")
            .arg(dir.join("main.clj"))
            .arg("-o")
            .arg(dir.join("app"))
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let mut child = Command::new(dir.join("app"))
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line.trim().parse().expect("porta");
        Self { child, port, dir }
    }

    /// A client connection with a five-second read timeout.
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One HTTP response read by its `content-length`.
struct Response {
    head: String,
    body: String,
}

impl Response {
    /// The status line, such as `HTTP/1.1 200 OK`.
    fn status(&self) -> &str {
        self.head.lines().next().unwrap_or("")
    }

    /// Whether the response announces that the server closes the connection.
    fn closes(&self) -> bool {
        self.head.contains("\r\nconnection: close\r\n")
    }
}

/// Reads one response from `stream`: the header block, then `content-length`
/// body bytes.
///
/// # Panics
///
/// Panics when the connection ends or times out first.
fn read_response(stream: &mut TcpStream) -> Response {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        assert_eq!(
            stream.read(&mut byte).unwrap(),
            1,
            "conexão terminou no cabeçalho"
        );
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map_or(0, |n| n.trim().parse::<usize>().unwrap());
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body).unwrap();
    Response {
        head,
        body: String::from_utf8(body).unwrap(),
    }
}

/// Sends `request` on `stream` and reads its response.
fn exchange(stream: &mut TcpStream, request: &str) -> Response {
    stream.write_all(request.as_bytes()).unwrap();
    read_response(stream)
}

/// Whether the server has closed `stream`: the next read reports end of file.
fn closed_by_server(stream: &mut TcpStream) -> bool {
    let mut byte = [0u8; 1];
    matches!(stream.read(&mut byte), Ok(0))
}

/// A keep-alive GET of `path`.
fn get(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n")
}

/// Serves several requests on one connection, with and without GC stress.
fn serves_many_requests_on_one_connection(name: &str, env: &[(&str, &str)]) {
    let server = Server::start(name, env);
    let mut stream = server.connect();
    for i in 0..5 {
        let response = exchange(&mut stream, &get(&format!("/r{i}")));
        assert_eq!(response.status(), "HTTP/1.1 200 OK");
        assert_eq!(response.body, format!("path /r{i}"));
        assert!(!response.closes(), "resposta {i}: {}", response.head);
    }
}

#[test]
fn one_connection_serves_many_requests() {
    serves_many_requests_on_one_connection("reuse", &[]);
    serves_many_requests_on_one_connection("reuse-gc", &[("CLJN_GC_STRESS", "1")]);
}

#[test]
fn idle_and_partial_clients_do_not_block_ready_ones() {
    let server = Server::start("fair", &[]);
    let _idle = server.connect();
    let mut partial = server.connect();
    partial.write_all(b"GET /slow HTTP/1.1\r\nHo").unwrap();
    let mut ready = server.connect();
    assert_eq!(exchange(&mut ready, &get("/ready")).body, "path /ready");
    partial.write_all(b"st: x\r\n\r\n").unwrap();
    assert_eq!(read_response(&mut partial).body, "path /slow");
}

#[test]
fn closing_requests_end_the_connection() {
    let server = Server::start("close", &[]);
    let mut asked = server.connect();
    let response = exchange(&mut asked, "GET /a HTTP/1.1\r\nConnection: close\r\n\r\n");
    assert!(response.closes() && response.body == "path /a");
    assert!(closed_by_server(&mut asked));
    let mut old = server.connect();
    let response = exchange(&mut old, "GET /b HTTP/1.0\r\n\r\n");
    assert!(response.closes() && response.body == "path /b");
    assert!(closed_by_server(&mut old));
    let mut malformed = server.connect();
    let response = exchange(&mut malformed, "BAD\r\n\r\n");
    assert_eq!(response.status(), "HTTP/1.1 400 Bad Request");
    assert!(response.closes());
    assert!(closed_by_server(&mut malformed));
}

#[test]
fn connection_closes_after_its_request_limit() {
    let server = Server::start("limit", &[]);
    let mut stream = server.connect();
    for i in 1..1000 {
        assert!(
            !exchange(&mut stream, &get("/n")).closes(),
            "requisição {i}"
        );
    }
    assert!(exchange(&mut stream, &get("/n")).closes());
    assert!(closed_by_server(&mut stream));
}

/// The server's open descriptor count, measured over a fresh connection.
fn open_descriptors(server: &Server) -> i64 {
    let mut stream = server.connect();
    exchange(&mut stream, &get("/fds")).body.parse().unwrap()
}

/// Polls the descriptor count for up to five seconds until it is at most
/// `limit`, returning the last count seen.
fn settled_descriptors(server: &Server, limit: i64) -> i64 {
    let mut count = open_descriptors(server);
    for _ in 0..50 {
        if count <= limit {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        count = open_descriptors(server);
    }
    count
}

#[test]
fn dropped_connections_release_their_descriptors() {
    let server = Server::start("fds", &[]);
    let counts: Vec<i64> = (0..300).map(|_| open_descriptors(&server)).collect();
    // The server may read a dropped client's EOF only after later requests, so
    // closes can lag on a loaded host: CI saw bursts of +15 that returned to the
    // baseline. A leak instead never returns, so the count must settle back.
    let first = counts[0];
    let settled = settled_descriptors(&server, first + 1);
    assert!(
        settled <= first + 1,
        "vazamento de descritor: {settled} após {counts:?}"
    );
}
