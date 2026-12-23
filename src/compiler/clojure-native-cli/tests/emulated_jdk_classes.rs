//! The `--[no-]emulated-jdk-classes` build option over the emulated JDK classes
//! (#893): resolved by default, left unresolved when the option disables them.

use std::{
    path::Path,
    process::{Command, Output},
};

/// A program that uses the emulated `java.util.Date` class and its `getTime`.
const DATE_PROGRAM: &str = "(let [d #inst \"2020-01-02T03:04:05.006Z\"]
                              (println (= java.util.Date (class d)) (.getTime d)))";

/// Builds `source` in an isolated source root, with the extra `options`.
fn build(dir: &Path, source: &str, options: &[&str]) -> Output {
    let input = dir.join("main.clj");
    std::fs::write(&input, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .args(options)
        .arg(input)
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap()
}

#[test]
fn emulated_date_class_resolves_by_default_and_when_enabled() {
    for options in [&[][..], &["--emulated-jdk-classes"][..]] {
        let dir = tempfile::tempdir().unwrap();
        let built = build(dir.path(), DATE_PROGRAM, options);
        assert!(
            built.status.success(),
            "{options:?}: {}",
            String::from_utf8_lossy(&built.stderr)
        );
        let run = Command::new(dir.path().join("app")).output().unwrap();
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, b"true 1577934245006\n");
    }
}

#[test]
fn disabled_emulation_leaves_the_date_class_unresolved() {
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), DATE_PROGRAM, &["--no-emulated-jdk-classes"]);
    assert_eq!(built.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert!(stderr.contains("E0101"), "{stderr}");
    assert!(stderr.contains("java.util.Date"), "{stderr}");
}

#[test]
fn uuid_from_string_follows_the_emulation_option() {
    let source = "(println (str (java.util.UUID/fromString \"1-2-3-4-5\")))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"00000001-0002-0003-0004-000000000005\n");
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("java.util.UUID/fromString"), "{stderr}");
}

#[test]
fn uuid_construction_and_big_integer_shifts_follow_the_emulation_option() {
    for (source, stdout, code, member) in [
        (
            "(println (str (java.util.UUID. 1 2)))",
            &b"00000000-0000-0001-0000-000000000002\n"[..],
            "E0140",
            "java.util.UUID",
        ),
        (
            "(println (.shiftLeft (biginteger 1) 3))",
            &b"8\n"[..],
            "E0141",
            ".shiftLeft",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let built = build(dir.path(), source, &[]);
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let run = Command::new(dir.path().join("app")).output().unwrap();
        assert_eq!(run.stdout, stdout, "{source}");
        let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
        assert_eq!(disabled.status.code(), Some(1), "{source}");
        let stderr = String::from_utf8_lossy(&disabled.stderr);
        assert!(stderr.contains(code) && stderr.contains(member), "{stderr}");
    }
}

#[test]
fn calendar_construction_follows_the_emulation_option() {
    let source = "(let [c (doto (java.util.GregorianCalendar. 2024 1 29 12 0 0)
                            (.setTimeZone (java.util.TimeZone/getTimeZone \"GMT+05:30\")))]
                    (println (.getTimeInMillis c)))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"1709188200000\n");
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("GregorianCalendar"), "{stderr}");
}

#[test]
fn simple_date_format_rejects_letters_it_cannot_format() {
    let source = "(println (try (java.text.SimpleDateFormat. \"EEE yyyy\")
                              (catch IllegalArgumentException e (.getMessage e))))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "SimpleDateFormat: o campo EEE não é suportado nativamente; use as letras y M d H m s S\n"
    );
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("SimpleDateFormat"), "{stderr}");
}

#[test]
fn proxy_of_another_class_stays_an_unresolved_function() {
    let dir = tempfile::tempdir().unwrap();
    let other = build(
        dir.path(),
        "(def o (proxy [Object] [] (toString [] \"x\")))",
        &[],
    );
    assert_eq!(other.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&other.stderr);
    assert!(stderr.contains("E0101"), "{stderr}");
    assert!(stderr.contains("proxy"), "{stderr}");
    let thread_local = "(println (.get (proxy [ThreadLocal] [] (initialValue [] 7))))";
    let disabled = build(dir.path(), thread_local, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("ThreadLocal"), "{stderr}");
}

#[test]
fn big_number_interop_follows_the_emulation_option() {
    let source = "(let [b (BigInteger. \"ff\" 16)]
                    (println (.toString b 2) (clojure.lang.Numbers/reduceBigInt (bigint 5))))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"11111111 5\n");
    // Without emulation the interop is unresolved again, while the numeric
    // tower itself (`bigint`) stays available.
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("E0140"), "{stderr}");
    assert!(stderr.contains("BigInteger"), "{stderr}");
}

#[test]
fn default_tokenizers_and_enumerations_follow_the_emulation_option() {
    let source = "(let [t (java.util.StringTokenizer. \"a b\")]
                    (println (.nextElement t) (enumeration-seq t)))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"a (b)\n");
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("StringTokenizer. com 1"), "{stderr}");
    let two_argument = "(println (.nextElement (java.util.StringTokenizer. \"a b\" \" \")))";
    let disabled = build(dir.path(), two_argument, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains(".nextElement com 0"), "{stderr}");
}

#[test]
fn string_readers_follow_the_emulation_option() {
    let source = "(println (.read (java.io.StringReader. \"ab\")))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"97\n");
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("E0140"), "{stderr}");
    assert!(stderr.contains("StringReader"), "{stderr}");
}

#[test]
fn string_writers_and_nio_files_follow_the_emulation_option() {
    let source = "(let [w (java.io.StringWriter.)] (.write w \"sw\") (println (str w)))
                  (println (try (java.nio.file.Files/delete (.toPath (java.io.File. \"/nonexistent-cljn\")))
                                (catch java.io.IOException e :missing)))";
    let dir = tempfile::tempdir().unwrap();
    let built = build(dir.path(), source, &[]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let run = Command::new(dir.path().join("app")).output().unwrap();
    assert_eq!(run.stdout, b"sw\n:missing\n");
    let disabled = build(dir.path(), source, &["--no-emulated-jdk-classes"]);
    assert_eq!(disabled.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&disabled.stderr);
    assert!(stderr.contains("java.io.StringWriter"), "{stderr}");
    assert!(stderr.contains("java.nio.file.Files"), "{stderr}");
}
