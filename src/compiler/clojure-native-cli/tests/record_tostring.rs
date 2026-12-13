//! Object.toString on compiled records, through str and host member calls.

use std::process::Command;

#[test]
fn record_tostring_preserves_dispatch_order_and_gc_safety() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("main.clj");
    let binary = dir.path().join("app");
    std::fs::write(&input, include_str!("fixtures/record_tostring/program.clj")).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(input)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    for stress in ["0", "1"] {
        let run = Command::new(&binary)
            .env("CLJN_GC_STRESS", stress)
            .output()
            .unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(
            run.stdout,
            b"\"<one>\" \"<two>\"\n\"[<one>:<two>]\" [\"one\" \"two\" \"one\" \"two\"]\nnil nil \"[null]\"\ntrue [\"one\" \"two\" \"one\" \"two\"]\n\"node failed\" :clean\n"
        );
    }
}
