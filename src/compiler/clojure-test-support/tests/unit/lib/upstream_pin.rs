//! The pinned official Clojure reader tests (#88) match their manifest.

use crate::checksum::hex_digest;
use std::fs;
use std::path::PathBuf;

/// Directory of the pinned Clojure 1.12.5 sources.
fn pin_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/upstream/clojure/1.12.5")
}

/// Every file the manifest lists exists with its recorded SHA-256, and the
/// manifest names the tag the conformance oracle is pinned to.
#[test]
fn pinned_official_reader_tests_match_their_manifest() {
    let directory = pin_directory();
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(directory.join("manifest.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["tag"], "clojure-1.12.5");
    let files = manifest["files"].as_array().unwrap();
    assert!(files
        .iter()
        .any(|file| file["path"] == "test/clojure/test_clojure/reader.cljc"));
    for file in files {
        let path = file["path"].as_str().unwrap();
        let bytes = fs::read(directory.join(path)).unwrap();
        assert_eq!(
            hex_digest(&bytes),
            file["sha256"].as_str().unwrap(),
            "{path}"
        );
    }
}
