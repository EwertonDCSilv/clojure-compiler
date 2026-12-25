//! Unit tests for output.rs: printing through `*out*` and `*err*` (#1195).

/// The value `source` prints with `pr`, with its stdout and stderr text.
fn run(source: &str) -> (String, String, String) {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp.eval_file("t.clj", source).expect("evaluates");
    (
        clojure_value::pr_str(&value),
        interp.take_output(),
        interp.take_errors(),
    )
}

#[test]
fn binding_out_to_err_redirects_printing() {
    let (_, out, err) =
        run("(binding [*out* *err*] (println \"problem\") (prn :x)) (println \"ok\")");
    assert_eq!(out, "ok\n");
    assert_eq!(err, "problem\n:x\n");
}

#[test]
fn a_string_writer_collects_text_and_str_reads_it() {
    let (value, out, _) = run(
        "(let [w (cljn.io/string-writer)] (binding [*out* w] (print 1) (newline) (flush)) (str w))",
    );
    assert_eq!(value, "\"1\\n\"");
    assert_eq!(out, "");
}

#[test]
fn with_out_str_captures_nested_output_only() {
    let (value, out, _) =
        run("(print :a) (with-out-str (print :b) (binding [*out* *out*] (print :c)))");
    assert_eq!(value, "\":b:c\"");
    assert_eq!(out, ":a");
}

#[test]
fn with_out_str_discards_the_text_when_the_body_fails() {
    let (value, out, _) = run(
        "(try (with-out-str (print :lost) (throw (ex-info \"x\" {}))) (catch Exception _ :caught))",
    );
    assert_eq!(value, ":caught");
    assert_eq!(out, "");
}

#[test]
fn flush_on_newline_is_bindable_and_newline_prints() {
    let (value, out, _) = run("(binding [*flush-on-newline* false] (newline) *flush-on-newline*)");
    assert_eq!(value, "false");
    assert_eq!(out, "\n");
}

#[test]
fn the_core_writer_primitives_write_and_read_string_writers() {
    let (value, out, _) = run(
        "(let [w (string-writer)] (write-to w \"a\") (write-to *out* \"b\") (flush-writer w)
           [(writer? w) (writer? 1) (writer->string w)])",
    );
    assert_eq!(value, "[true false \"a\"]");
    assert_eq!(out, "b");
}

#[test]
fn a_print_writer_writes_through_its_writer() {
    let (value, _, _) = run("(let [w (java.io.StringWriter.) p (java.io.PrintWriter. w)]
           (.print p nil) (.println p 1) (.println p) (str w))");
    assert_eq!(value, "\"null1\\n\\n\"");
}
