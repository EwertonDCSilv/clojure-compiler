//! Gate: the consumer crates expand core macros only through `clojure-expand`
//! (#1154).
//!
//! The analyzer, the macro interpreter and the CLI's user-macro stage must
//! not decide what a core macro means by matching its name: each must take
//! [`clojure_expand::macros::expand`], so that the two engines cannot diverge
//! when a macro changes in one of them. This test scans their sources for a
//! name of [`clojure_expand::macros::CORE_MACROS`] used as a `match` pattern
//! or compared with `==`/`!=`. [`ALLOWED`] lists the uses that are not an
//! expansion, each with its reason.

use clojure_expand::macros::CORE_MACROS;
use std::fs;
use std::path::{Path, PathBuf};

/// The consumer crates scanned, relative to `src/compiler`.
const CONSUMERS: [&str; 3] = [
    "clojure-analyzer/src",
    "clojure-interp/src",
    "clojure-native-cli/src",
];

/// `(file, name, reason)`: a use of a core macro name that is not an expansion.
const ALLOWED: [(&str, &str, &str); 12] = [
    (
        "clojure-analyzer/src/analysis.rs",
        "case",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "case",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-analyzer/src/analysis.rs",
        "letfn*",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-analyzer/src/analysis.rs",
        "case*",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-analyzer/src/analysis.rs",
        "reify",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-analyzer/src/reify_protocols.rs",
        "reify",
        "protocol reify the shared expander declined, given a type for build-time dispatch (#1365)",
    ),
    (
        "clojure-interp/src/protocols.rs",
        "reify",
        "protocol reify, which the shared expander declines until #540",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "case*",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "letfn*",
        "diagnostic of a form the expander declined",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "letfn",
        "message of a malformed shared expansion",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "for",
        "message of a malformed shared expansion",
    ),
    (
        "clojure-interp/src/shared_macros.rs",
        "doseq",
        "message of a malformed shared expansion",
    ),
];

/// Every `.rs` file under `dir`, recursively.
fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// Whether source `line` matches or compares the quoted name `name`.
fn names_in_dispatch(line: &str, name: &str) -> bool {
    let quoted = format!("\"{name}\"");
    let patterns = [
        format!("{quoted} =>"),
        format!("{quoted} |"),
        format!("| {quoted}"),
        format!("== {quoted}"),
        format!("!= {quoted}"),
    ];
    patterns
        .iter()
        .any(|pattern| line.contains(pattern.as_str()))
}

/// Whether the use of `name` in `file` is listed in [`ALLOWED`].
fn allowed(file: &str, name: &str) -> bool {
    ALLOWED.iter().any(|(f, n, _)| *f == file && *n == name)
}

/// `file:line: name` for each unlisted dispatch on a core macro name.
fn violations(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    CONSUMERS
        .iter()
        .for_each(|dir| rust_files(&root.join(dir), &mut files));
    let mut found = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(root)
            .expect("under root")
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(&path).expect("readable source");
        for (number, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for name in CORE_MACROS
                .iter()
                .filter(|name| names_in_dispatch(line, name))
            {
                if !allowed(&relative, name) {
                    found.push(format!("{relative}:{}: {name}", number + 1));
                }
            }
        }
    }
    found
}

#[test]
fn consumer_crates_do_not_dispatch_on_core_macro_names() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let found = violations(&root);
    assert!(
        found.is_empty(),
        "expand these through clojure_expand::macros::expand:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scanner_finds_match_arms_and_comparisons_of_exact_names() {
    assert!(names_in_dispatch(
        r#"        "when" => when(args),"#,
        "when"
    ));
    assert!(names_in_dispatch(
        r#"    "fn" | "when-let" => x,"#,
        "when-let"
    ));
    assert!(names_in_dispatch(r#"    if name == "cond" {"#, "cond"));
    assert!(!names_in_dispatch(r#"    "->>" => thread(args),"#, "->"));
    assert!(!names_in_dispatch(r#"    let message = "when";"#, "when"));
}

#[test]
fn every_allowed_use_is_still_present() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (file, name, reason) in ALLOWED {
        let source = fs::read_to_string(root.join(file)).expect("allowed file exists");
        assert!(
            source.lines().any(|line| names_in_dispatch(line, name)),
            "stale allowance {file} {name} ({reason})"
        );
    }
}
