//! Build-time byte streams, `read` of native readers, failed futures,
//! Bytes and reified `IReduceInit` folds, which Pedestal's and Ring's
//! stream and codec helpers use (#1363, #1364). Expected values
//! follow Clojure/JVM 1.12.5.

mod support;

use clojure_value::pr_str;

fn printed(source: &str) -> String {
    let mut interpreter = support::with_core().expect("core");
    interpreter
        .eval_source("test.clj", source)
        .map(|value| pr_str(&value))
        .expect(source)
}

#[test]
fn text_written_to_a_byte_output_stream_reads_back_as_utf8_bytes() {
    let source = "(let [out (java.io.ByteArrayOutputStream.)]
                    (binding [*out* (java.io.OutputStreamWriter. out)] (print \"é!\") (flush))
                    (.write out 300)
                    (let [in (java.io.ByteArrayInputStream. (.toByteArray out))]
                      [(.read in) (.read in) (.read in) (.read in) (.read in) (str out)]))";
    assert_eq!(printed(source), "[195 169 33 44 -1 \"é!,\"]");
}

#[test]
fn byte_streams_are_closeable_input_and_output_streams() {
    let source = "(let [in (java.io.ByteArrayInputStream. (.getBytes \"x\"))
                        out (java.io.ByteArrayOutputStream.)]
                    [(instance? java.io.InputStream in) (instance? java.io.Closeable in)
                     (instance? java.io.OutputStream out) (instance? java.io.Closeable out)
                     (instance? java.io.Closeable \"x\")])";
    assert_eq!(printed(source), "[true true true true false]");
}

#[test]
fn read_takes_one_form_at_a_time_from_a_reader() {
    let source = "(let [r (-> \"{:a 1} [2] ; c\" .getBytes java.io.ByteArrayInputStream.
                              java.io.InputStreamReader. java.io.PushbackReader.)
                        opts {:eof :end}]
                    [(read opts r) (read opts r) (read opts r)])";
    assert_eq!(printed(source), "[{:a 1} [2] :end]");
    let clojure = "(read (java.io.PushbackReader. (java.io.InputStreamReader.
                     (java.io.ByteArrayInputStream. (.getBytes \"(a b) c\")))))";
    assert_eq!(printed(clojure), "(a b)");
}

#[test]
fn a_future_keeps_what_its_body_threw_until_deref() {
    let source = "(let [f (future (throw (ex-info \"boom\" {})))]
                    [(realized? f)
                     (try @f (catch java.util.concurrent.ExecutionException e
                               (ex-message (.getCause e))))])";
    assert_eq!(printed(source), "[true \"boom\"]");
}

#[test]
fn reduce_folds_a_reified_ireduceinit_through_its_method() {
    let source = "(let [r (reify clojure.lang.IReduceInit
                            (reduce [this f init]
                              (f (f init (instance? clojure.lang.IReduceInit this)) 2)))]
                    [(reduce conj [] r) (reduce (fn [acc x] (if (number? x) (+ acc x) acc)) 10 r)])";
    assert_eq!(printed(source), "[[true 2] 12]");
}

#[test]
fn bytes_are_java_lang_byte_values() {
    let source = "(let [bs (.getBytes \"é\")]
                    [(class (aget bs 0)) (class (first bs)) (class (unchecked-byte 300))
                     (format \"%02X\" (aget bs 0)) (= (byte 1) 1)])";
    assert_eq!(
        printed(source),
        "[java.lang.Byte java.lang.Byte java.lang.Byte \"C3\" true]"
    );
}
