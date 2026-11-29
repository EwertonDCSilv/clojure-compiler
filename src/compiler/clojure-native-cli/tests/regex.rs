//! CLI regex reading, bootstrap data and explicit native execution boundary.

use std::process::Command;

#[test]
fn regex_can_be_read_and_evaluated_but_is_not_compiled_as_a_string() {
    let path = std::env::temp_dir().join(format!("cljn-regex-{}.clj", std::process::id()));
    std::fs::write(&path, r##"#"\d+""##).unwrap();
    let compiler = env!("CARGO_BIN_EXE_clojure-native");
    let read = Command::new(compiler)
        .arg("read")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    assert!(String::from_utf8(read.stdout)
        .unwrap()
        .contains(r##"#"\d+""##));
    let eval = Command::new(compiler)
        .arg("eval")
        .arg(r##"'#"\d+""##)
        .output()
        .unwrap();
    assert!(
        eval.status.success(),
        "{}",
        String::from_utf8_lossy(&eval.stderr)
    );
    assert_eq!(
        String::from_utf8(eval.stdout).unwrap().trim(),
        r##"#"\d+""##
    );
    let build = Command::new(compiler)
        .arg("build")
        .arg(&path)
        .arg("-o")
        .arg(path.with_extension("bin"))
        .output()
        .unwrap();
    assert_eq!(build.status.code(), Some(1));
    let error = String::from_utf8(build.stderr).unwrap();
    assert!(
        error.contains("E0100") && error.contains("regex"),
        "{error}"
    );
    assert!(!path.with_extension("bin").exists());
    std::fs::remove_file(path).unwrap();
}
