//! Manifest, dependency rule and search list contracts of the direct-mode
//! runtime cache.

use super::{dependency_paths, manifest_inputs, manifest_key_with, search_directories, Manifest};
use std::ffi::OsString;
use std::path::PathBuf;

const KEY: &str = "fde7c5710379cd53c0c608c1fc6a6f99ee246bacd77796bfd32852a817da6066";

/// A Unix second far after any file the tests create.
const LATER: i64 = i64::MAX;

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn dependency_rule_lists_headers_after_the_source() {
    let rule = "rt.o: rt.c /usr/include/stdio.h \\\n /usr/lib/gcc/x86_64/14/include/stddef.h \\\n /opt/my\\ headers/a.h\n";
    assert_eq!(
        dependency_paths(rule),
        paths(&[
            "/usr/include/stdio.h",
            "/usr/lib/gcc/x86_64/14/include/stddef.h",
            "/opt/my headers/a.h",
        ])
    );
}

#[test]
fn dependency_rule_without_prerequisites_lists_nothing() {
    assert!(dependency_paths("").is_empty());
    assert!(dependency_paths("rt.o: rt.c\n").is_empty());
}

#[test]
fn search_list_reads_only_the_angle_bracket_directories() {
    let verbose = "Using built-in specs.\n#include \"...\" search starts here:\n#include <...> search starts here:\n /usr/lib/gcc/x86_64-linux-gnu/14/include\n /usr/local/include\n /usr/include\nEnd of search list.\nCOMPILER_PATH=/usr/libexec\n";
    assert_eq!(
        search_directories(verbose),
        paths(&[
            "/usr/lib/gcc/x86_64-linux-gnu/14/include",
            "/usr/local/include",
            "/usr/include",
        ])
    );
    assert!(search_directories("no list").is_empty());
}

#[test]
fn inputs_add_header_directories_once() {
    let inputs = manifest_inputs(
        paths(&["/usr/include/stdio.h", "/usr/include/sys/stat.h"]),
        paths(&["/usr/include", "/usr/local/include"]),
    );
    assert_eq!(
        inputs,
        paths(&[
            "/usr/include",
            "/usr/include/stdio.h",
            "/usr/include/sys",
            "/usr/include/sys/stat.h",
            "/usr/local/include",
        ])
    );
}

#[test]
fn manifest_round_trips_and_stays_current_while_inputs_are_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    let header = directory.path().join("a header.h");
    std::fs::write(&header, "int a;").unwrap();
    let inputs = vec![directory.path().to_path_buf(), header.clone()];
    let manifest = Manifest::record(KEY.to_string(), &inputs, LATER).unwrap();

    let parsed = Manifest::parse(&manifest.render()).unwrap();
    assert_eq!(parsed, manifest);
    assert_eq!(parsed.object_key, KEY);
    assert!(parsed.is_current());

    std::fs::write(&header, "int a; int b;").unwrap();
    assert!(!parsed.is_current());
}

#[test]
fn a_new_entry_in_a_searched_directory_invalidates_the_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let inputs = vec![directory.path().to_path_buf()];
    let manifest = Manifest::record(KEY.to_string(), &inputs, LATER).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(directory.path().join("shadow.h"), "").unwrap();
    assert!(!manifest.is_current());
}

#[test]
fn a_removed_input_invalidates_the_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let header = directory.path().join("a.h");
    std::fs::write(&header, "").unwrap();
    let manifest = Manifest::record(KEY.to_string(), std::slice::from_ref(&header), LATER).unwrap();
    std::fs::remove_file(&header).unwrap();
    assert!(!manifest.is_current());
}

#[test]
fn recording_rejects_missing_too_new_or_unstorable_inputs() {
    let directory = tempfile::tempdir().unwrap();
    let header = directory.path().join("a.h");
    std::fs::write(&header, "").unwrap();
    assert!(
        Manifest::record(KEY.to_string(), &[directory.path().join("absent.h")], LATER).is_none()
    );
    assert!(Manifest::record(KEY.to_string(), std::slice::from_ref(&header), 0).is_none());
    let newline = directory.path().join("a\nb.h");
    std::fs::write(&newline, "").unwrap();
    assert!(Manifest::record(KEY.to_string(), &[newline], LATER).is_none());
}

#[test]
fn parsing_rejects_malformed_manifests() {
    let input = "1 2 3 4 5 6 7 /usr/include/stdio.h";
    assert!(Manifest::parse(&format!("cljn-runtime-manifest-v1\n{KEY}\n{input}\n")).is_some());
    for text in [
        String::new(),
        format!("cljn-runtime-manifest-v0\n{KEY}\n"),
        "cljn-runtime-manifest-v1\nnot-a-key\n".to_string(),
        format!("cljn-runtime-manifest-v1\n{KEY}\n1 2 3 4 5 6 /usr/include/stdio.h\n"),
        format!("cljn-runtime-manifest-v1\n{KEY}\n1 2 3 4 5 6 7 \n"),
        format!("cljn-runtime-manifest-v1\n{KEY}\n-1 2 3 4 5 6 7 /a.h\n"),
    ] {
        assert!(Manifest::parse(&text).is_none(), "{text:?}");
    }
}

#[test]
fn manifest_keys_distinguish_source_flags_toolchain_and_environment() {
    let none: Vec<Option<OsString>> = vec![None, None];
    let first = manifest_key_with(b"int a;", &["-O3"], b"cc-a", &none);
    assert_eq!(
        first,
        manifest_key_with(b"int a;", &["-O3"], b"cc-a", &none)
    );
    assert_ne!(
        first,
        manifest_key_with(b"int b;", &["-O3"], b"cc-a", &none)
    );
    assert_ne!(
        first,
        manifest_key_with(b"int a;", &["-O2"], b"cc-a", &none)
    );
    assert_ne!(
        first,
        manifest_key_with(b"int a;", &["-O3"], b"cc-b", &none)
    );
    let cpath = vec![Some(OsString::from("/opt/include")), None];
    assert_ne!(
        first,
        manifest_key_with(b"int a;", &["-O3"], b"cc-a", &cpath)
    );
    let empty = vec![Some(OsString::new()), None];
    assert_ne!(
        first,
        manifest_key_with(b"int a;", &["-O3"], b"cc-a", &empty)
    );
}
