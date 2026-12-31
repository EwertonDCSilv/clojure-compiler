//! Java interop through the closed host-class registry (ADR-0021, #323).
//!
//! The JVM-matched member results are covered by the conformance case
//! `e.java_interop.string_members`; these tests cover the native-only contracts:
//! E0140/E0141 build diagnostics and the catchable `:unsupported-host-call` error.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Writes `source` to an isolated directory and builds it into `app`.
fn build(name: &str, source: &str) -> (PathBuf, Output) {
    let dir = std::env::temp_dir().join(format!("cljn-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.clj"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_clojure-native"))
        .arg("build")
        .arg(dir.join("main.clj"))
        .arg("-o")
        .arg(dir.join("app"))
        .output()
        .unwrap();
    (dir, output)
}

/// The build's stderr, which must report a failure.
fn build_error(name: &str, source: &str) -> String {
    let (_, output) = build(name, source);
    assert!(!output.status.success(), "build unexpectedly succeeded");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn an_unregistered_class_is_e0140_with_its_span() {
    let stderr = build_error("class", "(defn f [] (StringBuffer.))\n(f)\n");
    assert!(
        stderr.contains("error[E0140]: classe do host não suportada: StringBuffer"),
        "{stderr}"
    );
    assert!(stderr.contains("main.clj:1:12"), "{stderr}");
    let stderr = build_error("static", "(println (StringBuffer/valueOf \"7\"))\n");
    assert!(
        stderr.contains("error[E0140]: classe do host não suportada: StringBuffer"),
        "{stderr}"
    );
    // java.lang.Short is a registered class value since #1355, so its
    // unsupported member is E0141 instead.
    let stderr = build_error("member", "(println (Short/valueOf \"7\"))\n");
    assert!(
        stderr.contains("error[E0141]: membro do host não suportado: Short/valueOf"),
        "{stderr}"
    );
}

#[test]
fn an_unregistered_catch_class_is_e0140_at_the_class() {
    let stderr = build_error(
        "catch",
        "(println (try (throw :x)\n  (catch IllegalArgumentExeption e :typo)))\n",
    );
    assert!(
        stderr.contains("error[E0140]: classe do host não suportada: IllegalArgumentExeption"),
        "{stderr}"
    );
    assert!(stderr.contains("main.clj:2:10"), "{stderr}");
}

#[test]
fn an_unregistered_member_is_e0141() {
    let stderr = build_error("member", "(defn f [s] (.reverse s))\n(f \"a\")\n");
    assert!(
        stderr.contains("error[E0141]: membro do host não suportado: .reverse com 0 argumento(s)"),
        "{stderr}"
    );
    let stderr = build_error("arity", "(println (.length \"a\" 1))\n");
    assert!(stderr.contains("error[E0141]"), "{stderr}");
}

/// An unsupported receiver throws a catchable host error; `.charAt` out of
/// range throws the JVM's `StringIndexOutOfBoundsException` (#1386).
#[test]
fn an_unsupported_receiver_throws_a_catchable_host_error() {
    let source = "(defn -main []\n  (println (try (.length [1 2]) (catch Exception e (ex-data e))))\n  \
                  (println (try (.charAt \"ab\" 5) (catch Exception e (.getName (class e))))))\n(-main)\n";
    let (dir, output) = build("receiver", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        "{:kind :unsupported-host-call, :member length, :type clojure.lang.PersistentVector}\njava.lang.StringIndexOutOfBoundsException\n"
    );
}

#[test]
fn string_builder_errors_are_catchable_host_errors() {
    let source = "(defn kind [f] (try (f) (catch Exception e (:kind (ex-data e)))))\n\
                  (defn -main []\n  \
                  (println (kind #(StringBuilder. -1)) (kind #(.capacity \"s\"))\n           \
                  (kind #(.append \"s\" \"x\")) (kind #(.toString nil)))\n  \
                  (println (try (.length (StringBuilder. :k)) (catch Exception e (:type (ex-data e))))\n           \
                  (type (StringBuilder.)) (.length (StringBuilder. (StringBuilder. \"ab\")))))\n(-main)\n";
    let (dir, output) = build("builder", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":negative-array-size :unsupported-host-call :unsupported-host-call :unsupported-host-call\n\
         clojure.lang.Keyword java.lang.StringBuilder 2\n"
    );
}

/// Builds and runs `source`, returning its stdout and stderr; the build must
/// succeed.
fn run(name: &str, source: &str) -> (bool, String, String) {
    let (dir, output) = build(name, source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    (
        run.status.success(),
        String::from_utf8(run.stdout).unwrap(),
        String::from_utf8(run.stderr).unwrap(),
    )
}

#[test]
fn throwables_print_without_native_frames() {
    let source = "(defn -main []\n  \
                  (let [e (RuntimeException. \"outer\" (ex-info \"inner\" {:k 1}))]\n    \
                  (println (vec (.getStackTrace e)) (alength (.getStackTrace (Exception.))))\n    \
                  (println e)\n    \
                  (println (StackTraceElement. \"a.B\" \"m\" \"b.clj\" -1)\n             \
                  (str (StackTraceElement. \"a.B\" \"m\" \"b.clj\" -1))\n             \
                  (str (StackTraceElement. \"a.B\" \"m\" nil 3)))))\n(-main)\n";
    let (ok, stdout, stderr) = run("throwable-print", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "[] 0\n\
         #error {:cause inner, :data {:k 1}, :via [{:type java.lang.RuntimeException, :message outer} \
         {:type clojure.lang.ExceptionInfo, :message inner, :data {:k 1}}], :trace []}\n\
         [a.B m b.clj -1] a.B.m(b.clj) a.B.m(Unknown Source)\n"
    );
}

#[test]
fn native_exception_rules_hold_for_plain_values_and_unregistered_names() {
    let source = "(defn -main []\n  \
                  (println (try (throw {:kind :io}) (catch RuntimeException _ :runtime)\n                \
                  (catch Exception e (ex-data e))))\n  \
                  (println (try (throw :boom) (catch IllegalStateException _ :state) (catch Throwable e e)))\n  \
                  (println (try (ex-info \"m\" nil) (catch IllegalArgumentException e (.getMessage e))))\n  \
                  (println (try (.getMessage \"s\") (catch Exception e (:member (ex-data e)))))\n  \
                  (println (ex-message {:a 1}) (ex-cause :k) (ex-data (Exception. \"x\")))\n  \
                  (throw (IllegalStateException. \"fatal\")))\n(-main)\n";
    let (ok, stdout, stderr) = run("throwable-rules", source);
    assert!(!ok, "an uncaught throwable must fail the process");
    assert_eq!(
        stdout,
        "{:kind :io}\n:boom\nAdditional data must be non-nil.\ngetMessage\nnil nil nil\n"
    );
    assert!(
        stderr.contains("exceção não capturada: #error {:cause fatal, :via [{:type java.lang.IllegalStateException"),
        "{stderr}"
    );
}

#[test]
fn statics_and_atomic_long_follow_native_ranges_and_forms() {
    let source = "(ns app (:import java.util.concurrent.atomic.AtomicLong))\n\
                  (defn -main []\n  \
                  (let [a (AtomicLong. 2)] (.incrementAndGet a) (println a (str a)))\n  \
                  (println (System/getProperty \"user.dir\"))\n  \
                  (println (Long/parseLong \"4611686018427387904\")\n           \
                  (try (Long/parseLong \"9223372036854775808\")\n                \
                  (catch NumberFormatException e (.getMessage e))))\n  \
                  (println (try (.get \"s\") (catch Exception e (:member (ex-data e))))\n           \
                  (try (Math/floorDiv 1.5 2) (catch Exception e (:member (ex-data e))))\n           \
                  (System/console)))\n(-main)\n";
    let (ok, stdout, stderr) = run("statics", source);
    assert!(ok, "{stderr}");
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(
        stdout,
        format!(
            "#object[java.util.concurrent.atomic.AtomicLong \"3\"] 3\n{}\n\
             4611686018427387904 For input string: \"9223372036854775808\"\nget floorDiv nil\n",
            cwd.display()
        )
    );
}

#[test]
fn record_fields_writers_and_print_methods_have_native_error_contracts() {
    let source = "(defrecord Box [name])\n\
                  (defrecord Bad [v])\n\
                  (defmethod print-method Bad [b w] (throw (ex-info \"no print\" {:kind :bad})))\n\
                  (defn kind [f] (try (f) (catch Exception e (:kind (ex-data e)))))\n\
                  (defn -main []\n  \
                  (println (.name (->Box 1)) (kind #(.name {:name 1})) (kind #(.write \"s\" \"x\")))\n  \
                  (println (with-out-str (.write *out* 65) (.write *out* \\b) (.write *out* \"c\")))\n  \
                  (println (kind #(pr-str [(->Bad 1)])) (kind #(.write *out* 1.5)))\n  \
                  (println (pr-str [(->Box 2)])))\n(-main)\n";
    let (ok, stdout, stderr) = run("print-method", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "1 :unsupported-host-call :unsupported-host-call\nAbc\n:bad :unsupported-host-call\n[#Box{:name 2}]\n"
    );
}

#[test]
fn url_codecs_support_only_utf_8() {
    let source = "(ns app.main (:import (java.net URLEncoder URLDecoder)))\n\
                  (println (URLEncoder/encode \"a b\" \"UTF8\") (URLDecoder/decode \"a+b\" \"Utf-8\"))\n\
                  (println (try (URLEncoder/encode \"a\" \"ISO-8859-1\") (catch Exception e (ex-data e))))\n\
                  (println (try (URLDecoder/decode \"a\" nil) (catch Exception e (:member (ex-data e)))))\n";
    let (ok, stdout, stderr) = run("url-charsets", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "a+b a b\n\
         {:kind :unsupported-host-call, :member encode, :type java.lang.String}\n\
         decode\n"
    );
}

#[test]
fn an_infinite_repeat_rejects_count_and_printing() {
    let source = "(let [r (repeat 1)]\n  \
                  (println (try (count r) (catch Exception e (ex-data e))))\n  \
                  (println (try (str r) (catch Exception e (:operation (ex-data e)))))\n  \
                  (println (try (pr-str [r]) (catch Exception e (:operation (ex-data e)))))\n  \
                  (println (take 2 r) (type r)))\n";
    let (ok, stdout, stderr) = run("repeat-infinite", source);
    assert!(ok, "{stderr}");
    assert_eq!(
        stdout,
        "{:kind :infinite-sequence, :operation :count}\n:print\n:print\n(1 1) clojure.lang.Repeat\n"
    );
}

#[test]
fn string_affix_tests_reject_non_string_arguments() {
    let source = "(defn kind [f] (try (f) (catch Exception e (:kind (ex-data e)))))\n\
                  (println (kind #(.startsWith \"ab\" nil)) (kind #(.startsWith \"ab\" \"a\" nil))\n  \
                  (kind #(.endsWith \"ab\" 1)) (kind #(.endsWith [\\a] \"a\")))\n";
    let (dir, output) = build("affixes", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":unsupported-host-call :unsupported-host-call :unsupported-host-call :unsupported-host-call\n"
    );
}

#[test]
fn unrelated_class_methods_make_dispatch_ambiguous() {
    let source = "(defmulti kind type)\n\
                  (defmethod kind java.util.Map [_] :map)\n\
                  (defmethod kind clojure.lang.Counted [_] :counted)\n\
                  (println (kind [1]) (try (kind {}) (catch Exception e (ex-data e))))\n";
    let (dir, output) = build("ambiguous", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":counted {:kind :ambiguous-dispatch, :dispatch-value clojure.lang.PersistentArrayMap}\n"
    );
}

#[test]
fn java_io_views_reject_other_charsets_and_a_second_unread() {
    let source = "(ns app (:import (java.io ByteArrayInputStream ByteArrayOutputStream IOException\n\
                  InputStreamReader OutputStreamWriter PushbackInputStream)))\n\
                  (defn kind [f] (try (f) (catch IOException e (ex-message e))\n  \
                  (catch Exception e (:kind (ex-data e)))))\n\
                  (def in (PushbackInputStream. (ByteArrayInputStream. (.toByteArray (ByteArrayOutputStream.)))))\n\
                  (println (kind #(InputStreamReader. in \"ISO-8859-1\"))\n  \
                  (kind #(OutputStreamWriter. (ByteArrayOutputStream.) \"UTF-16\"))\n  \
                  (kind #(do (.unread in 1) (.unread in 2)))\n  \
                  (.read in) (.read in) (.close in) (kind #(.toByteArray in)))\n";
    let (dir, output) = build("io_views", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":unsupported-host-call :unsupported-host-call Push back buffer is full 1 -1 nil \
         :unsupported-host-call\n"
    );
}

#[test]
fn java_nio_channels_need_native_streams_and_buffers() {
    let source = "(ns app (:import (java.io ByteArrayOutputStream) (java.nio ByteBuffer)\n\
                  (java.nio.channels Channels)))\n\
                  (defn kind [f] (try (f) (catch Exception e (:kind (ex-data e)))))\n\
                  (def out (ByteArrayOutputStream.))\n\
                  (def channel (Channels/newChannel out))\n\
                  (println (kind #(Channels/newChannel \"text\")) (kind #(.write channel \"text\"))\n  \
                  (kind #(Channels/newInputStream channel)) (kind #(.position \"text\"))\n  \
                  (.write channel (ByteBuffer/allocate 2)) (count (.toByteArray out)))\n";
    let (dir, output) = build("nio", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":unsupported-host-call :unsupported-host-call :unsupported-host-call \
         :unsupported-host-call 2 2\n"
    );
}

#[test]
fn string_replace_members_reject_mixed_and_invalid_arguments() {
    let source = "(defn kind [f] (try (f) (catch java.util.regex.PatternSyntaxException _ :syntax)\n  \
                  (catch NumberFormatException _ :number) (catch Exception e (:kind (ex-data e)))))\n\
                  (println (kind #(.replace \"ab\" \\a \"b\")) (kind #(.replace [1] \"a\" \"b\"))\n  \
                  (kind #(.replaceAll \"ab\" \"(\" \"x\")) (kind #(.toLowerCase 1))\n  \
                  (kind #(.equalsIgnoreCase 1 \"a\")) (kind #(Long/valueOf \"x\")))\n";
    let (dir, output) = build("replace-members", source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(dir.join("app")).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        ":unsupported-host-call :unsupported-host-call :syntax :unsupported-host-call \
         :unsupported-host-call :number\n"
    );
}
