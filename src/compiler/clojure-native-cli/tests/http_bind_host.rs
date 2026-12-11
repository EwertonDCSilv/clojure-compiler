//! HTTP listener bind address (#645).
//!
//! `cljn.pedestal.service/start!` accepts `:host`, and `http-server-open` a second
//! IPv4 argument: "0.0.0.0" binds every interface, as a container needs, while
//! the default stays 127.0.0.1. An invalid host throws `:invalid-host`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const PROGRAM: &str = r#"(ns svc.host
  (:require [cljn.http.response :as resp]
            [cljn.pedestal.connector :as conn]
            [cljn.pedestal.service :as svc]))
(defn handler [req] (resp/ok "up"))
(defn kind-of [opts]
  (try (svc/start! (conn/create-connector handler) opts) :opened
       (catch Throwable e (get e :kind))))
(defn -main []
  (println (kind-of {:port 0 :host "example.invalid"}) (kind-of {:port 0 :host "::1"}))
  (let [running (svc/start! (conn/create-connector handler) {:port 0 :host "0.0.0.0"})]
    (println (svc/server-port running))
    (flush)
    (println (svc/serve-one! running))))
(-main)"#;

/// Creates an isolated scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cljn-bind-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Builds `source` as `main.clj` inside `dir` and returns the executable path.
fn build(dir: &Path, source: &str) -> PathBuf {
    let input = dir.join("main.clj");
    let exe = dir.join("app");
    std::fs::write(&input, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "build falhou: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    exe
}

/// Whether a C toolchain is available to link generated programs.
fn have_cc() -> bool {
    Command::new("cc").arg("--version").output().is_ok()
}

/// Local addresses (`ADDR:PORT`, hex) of the IPv4 sockets listening on `port`.
fn listening_addresses(port: u16) -> Vec<String> {
    let table = std::fs::read_to_string("/proc/net/tcp").unwrap_or_default();
    let suffix = format!(":{port:04X}");
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let listening = fields.get(3) == Some(&"0A");
            let local = *fields.get(1)?;
            (listening && local.ends_with(&suffix)).then(|| local.to_string())
        })
        .collect()
}

#[test]
fn service_binds_the_requested_host_and_rejects_invalid_hosts() {
    if !have_cc() {
        return;
    }
    let dir = scratch("service");
    let exe = build(&dir, PROGRAM);
    let mut child = Command::new(&exe)
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn servidor");
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut kinds = String::new();
    reader.read_line(&mut kinds).unwrap();
    let mut port_line = String::new();
    reader.read_line(&mut port_line).unwrap();
    let port: u16 = port_line.trim().parse().expect("porta");
    let bound = listening_addresses(port);

    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(client, "GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    let mut rest = String::new();
    reader.read_to_string(&mut rest).unwrap();
    let status = child.wait().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(kinds.trim(), ":invalid-host :invalid-host");
    if std::path::Path::new("/proc/net/tcp").exists() {
        assert_eq!(bound, vec![format!("00000000:{port:04X}")]);
    }
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response:?}");
    assert_eq!(rest.trim(), ":served");
    assert!(status.success(), "{status:?}");
}
