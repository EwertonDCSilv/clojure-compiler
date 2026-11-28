//! Integrity contract for the pinned upstream Pedestal protocol source.

use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[test]
fn original_protocol_source_is_byte_exact_and_drives_both_execution_cases() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read(
        root.join("tests/upstream/pedestal/0.8.2-beta-10/io/pedestal/service/protocols.clj"),
    )
    .unwrap();
    assert_eq!(
        Sha256::digest(&source)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        "4cfb5705d099107cda0e8c1508da474d4d935d3e7587bf8a712d82bd243eea20"
    );
    for name in ["service-protocols", "service-protocols-gc"] {
        let input = std::fs::read(root.join(format!(
            "tests/conformance/level-d-pure-libraries/pedestal/{name}/input.clj"
        )))
        .unwrap();
        assert!(
            input.starts_with(&source),
            "changed upstream prefix: {name}"
        );
    }
}
