//! `clojure-native build --link-report`, the direct ELF dependencies of the
//! executables it describes (#1211), and what a program that does not use an
//! optional capability leaves out of its executable (#1212, #1213, #1214,
//! #1277).

use std::path::Path;
use std::process::Command;

/// An executable built in a fresh directory, removed on drop.
struct Built {
    /// The directory holding the source, the executable and the report.
    project: tempfile::TempDir,
}

impl Built {
    /// Builds `program`, writing a link report, and checks that it succeeds.
    fn new(program: &str) -> Self {
        let project = tempfile::tempdir().unwrap();
        let dir = project.path();
        let source = dir.join("source.clj");
        std::fs::write(&source, program).unwrap();
        let status = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
            .arg("build")
            .arg(&source)
            .arg("-o")
            .arg(dir.join("app"))
            .arg("--link-report")
            .arg(dir.join("reports").join("link.tsv"))
            .env_remove("CC")
            .env("CLJN_RUNTIME_CACHE_DIR", dir.join("cache"))
            .status()
            .unwrap();
        assert!(status.success());
        Built { project }
    }

    /// The path of the executable.
    fn executable(&self) -> std::path::PathBuf {
        self.project.path().join("app")
    }

    /// The link report.
    fn report(&self) -> String {
        std::fs::read_to_string(self.project.path().join("reports").join("link.tsv")).unwrap()
    }

    /// The stdout of a successful run of the executable.
    fn run(&self) -> Vec<u8> {
        let run = Command::new(self.executable()).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        run.stdout
    }

    /// The names `nm` lists for the executable, defined and undefined.
    fn symbols(&self) -> Vec<String> {
        let listing = Command::new("nm").arg(self.executable()).output().unwrap();
        assert!(listing.status.success(), "{listing:?}");
        String::from_utf8(listing.stdout)
            .unwrap()
            .lines()
            .filter_map(|line| Some(line.split_whitespace().last()?.to_owned()))
            .collect()
    }
}

/// Builds `program` with a link report in a fresh directory and returns
/// the report, the `readelf -d` dependencies and the program's stdout.
fn build_with_report(program: &str) -> (String, Vec<String>, Vec<u8>) {
    let built = Built::new(program);
    (built.report(), needed(&built.executable()), built.run())
}

/// The `NEEDED` entries of the executable at `path`.
fn needed(path: &Path) -> Vec<String> {
    let dynamic = Command::new("readelf")
        .arg("-d")
        .arg(path)
        .output()
        .unwrap();
    assert!(dynamic.status.success(), "{dynamic:?}");
    String::from_utf8(dynamic.stdout)
        .unwrap()
        .lines()
        .filter(|line| line.contains("(NEEDED)"))
        .filter_map(|line| Some(line.split('[').nth(1)?.trim_end_matches(']').to_owned()))
        .collect()
}

/// The module names of the `module` records of `report`, deduplicated in order.
fn modules(report: &str) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for line in report.lines().filter(|line| line.starts_with("module\t")) {
        let name = line.split('\t').nth(1).unwrap();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[test]
#[cfg(target_os = "linux")]
fn a_plain_program_reports_core_and_needs_only_libc() {
    let (report, needed, stdout) = build_with_report("(println (+ 20 22))");
    assert_eq!(stdout, b"42\n");
    assert!(
        report.starts_with("# clojure-native link report v1"),
        "{report}"
    );
    assert!(report.contains("module\tcore\talways\n"), "{report}");
    assert!(
        !report.contains("module\thttp\t") && !report.contains("library\t"),
        "{report}"
    );
    assert_eq!(needed, ["libc.so.6"], "{report}");
}

#[test]
#[cfg(target_os = "linux")]
fn a_math_program_reports_the_math_module_and_needs_libm() {
    let (report, needed, stdout) = build_with_report("(println (Math/sqrt 16.0))");
    assert_eq!(stdout, b"4.0\n");
    assert!(
        report.contains("module\tmath\tsymbol\tcljn_math\n"),
        "{report}"
    );
    assert!(report.contains("library\t-lm\tmodule\tmath\n"), "{report}");
    assert!(
        needed.iter().any(|lib| lib.starts_with("libm.so")),
        "{needed:?}"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn an_http_program_reports_the_http_module_without_new_libraries() {
    let program = "(let [s (http-server-open 0)] (println (pos? (http-server-port s))) (http-server-close s))";
    let (report, needed, stdout) = build_with_report(program);
    assert_eq!(stdout, b"true\n");
    assert!(
        report.contains("module\thttp\tsymbol\tcljn_http_server_open\n"),
        "{report}"
    );
    assert_eq!(needed, ["libc.so.6"], "{report}");
}

#[test]
#[cfg(target_os = "linux")]
fn the_report_is_deterministic() {
    let program = "(println (Math/sqrt 16.0) (re-find #\"a+\" \"baa\"))";
    let (first, _, _) = build_with_report(program);
    let (second, _, _) = build_with_report(program);
    assert_eq!(first, second);
    assert!(modules(&first).starts_with(&["core"]), "{first}");
}

/// The symbols of `symbols` that contain one of `markers`.
fn matching<'a>(symbols: &'a [String], markers: &[&str]) -> Vec<&'a String> {
    symbols
        .iter()
        .filter(|symbol| markers.iter().any(|marker| symbol.contains(marker)))
        .collect()
}

/// Symbol fragments of the regex engine and its compiled-core callers.
const REGEX_MARKERS: &[&str] = &["cljn_regex_", "rxp_", "rxm_", "clojure_core__regex-"];

/// Symbol fragments of the network module and the socket calls it makes.
const NETWORK_MARKERS: &[&str] = &["cljn_http_", "http_server", "socket@", "listen@", "accept"];

/// Symbol fragments of core.async and the future machinery of the core.
const ASYNC_MARKERS: &[&str] = &["clojure_core_async", "future-call", "clojure_core__thread"];

#[test]
#[cfg(target_os = "linux")]
fn a_plain_program_links_no_regex_network_or_async_code() {
    let built = Built::new("(println (+ 20 22) [1 :a \"s\"])");
    assert_eq!(built.run(), b"42 [1 :a s]\n");
    let report = built.report();
    assert!(!modules(&report).contains(&"regex"), "{report}");
    let symbols = built.symbols();
    for markers in [REGEX_MARKERS, NETWORK_MARKERS, ASYNC_MARKERS] {
        assert_eq!(matching(&symbols, markers), Vec::<&String>::new());
    }
}

#[test]
#[cfg(target_os = "linux")]
fn programs_that_use_regex_network_or_async_link_that_code() {
    let program = "(ns app (:require [clojure.core.async :as a]))\n\
        (let [c (a/chan 1)] (a/>!! c 7) (println (a/<!! c) (re-find #\"a+\" \"baa\")))\n\
        (let [s (http-server-open 0)] (println (pos? (http-server-port s))) (http-server-close s))";
    let built = Built::new(program);
    assert_eq!(built.run(), b"7 aa\ntrue\n");
    let report = built.report();
    assert!(
        report.contains("module\tregex\tsymbol\tcljn_regex_find\n"),
        "{report}"
    );
    let symbols = built.symbols();
    for markers in [REGEX_MARKERS, NETWORK_MARKERS, ASYNC_MARKERS] {
        assert!(!matching(&symbols, markers).is_empty(), "{markers:?}");
    }
}

/// The largest accepted executable of a minimal program: the 317 768 bytes of
/// `(println (+ 20 22))` once the date printers became lazy, plus 5% (#1277).
/// Master `82c07e0c` built it in 426 152 bytes.
const MINIMAL_PROGRAM_BYTES: u64 = 333_656;

#[test]
#[cfg(target_os = "linux")]
fn a_minimal_program_stays_within_the_size_budget() {
    let built = Built::new("(println (+ 20 22))");
    let bytes = std::fs::metadata(built.executable()).unwrap().len();
    assert!(
        bytes <= MINIMAL_PROGRAM_BYTES,
        "{bytes} bytes > {MINIMAL_PROGRAM_BYTES}"
    );
}

/// ADR-0032 (#1381): the HAMT paths of a hash-map program count the bits of
/// a node bitmap with the `popcnt` instruction, not a libgcc routine.
#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn hash_map_nodes_count_bits_with_popcnt() {
    let built = Built::new("(prn (count (reduce #(assoc %1 %2 %2) {} (range 100))))");
    assert_eq!(built.run(), b"100\n");
    let listing = Command::new("objdump")
        .args(["-d", "--no-show-raw-insn"])
        .arg(built.executable())
        .output()
        .unwrap();
    assert!(listing.status.success(), "{listing:?}");
    let text = String::from_utf8_lossy(&listing.stdout);
    assert!(text.contains("popcnt"), "no popcnt instruction");
    assert!(!built
        .symbols()
        .iter()
        .any(|symbol| symbol == "__popcountdi2"));
}
