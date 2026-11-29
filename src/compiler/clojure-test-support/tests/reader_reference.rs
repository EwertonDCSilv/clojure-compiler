//! Offline integrity of the opt-in reader identity profile exported from Clojure.

use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

#[test]
fn pinned_resolution_profile_has_exact_version_counts_and_hashes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../clojure-reader/data");
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join("clojure-1.12.5-resolver.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["schema"], 1);
    assert_eq!(manifest["clojure"], "1.12.5");
    for (name, hash) in manifest["files"].as_object().unwrap() {
        let bytes = fs::read(root.join(name)).unwrap();
        assert_eq!(
            Sha256::digest(bytes)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
            hash.as_str().unwrap(),
            "{name}"
        );
    }
    let table = fs::read_to_string(root.join("clojure-1.12.5-resolver.tsv")).unwrap();
    let mut names = BTreeSet::new();
    let (mut vars, mut classes) = (0, 0);
    for row in table.lines().skip(1) {
        let columns: Vec<_> = row.split('\t').collect();
        assert_eq!(columns.len(), 3);
        assert!(names.insert((columns[0], columns[1])));
        match columns[0] {
            "var" => {
                assert!(columns[2].starts_with("clojure.core/"));
                vars += 1;
            }
            "class" => {
                assert!(columns[2].contains('.'));
                classes += 1;
            }
            other => panic!("unknown profile binding {other}"),
        }
    }
    assert_eq!(vars, 679);
    assert_eq!(classes, 96);
    assert_eq!(manifest["core_vars"], vars);
    assert_eq!(manifest["classes"], classes);
    let specials = fs::read_to_string(root.join("clojure-1.12.5-specials.txt")).unwrap();
    let names = specials.lines().collect::<Vec<_>>();
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(names.len(), 24);
    assert_eq!(manifest["specials"], names.len());
}
