//! Unit tests for data_readers.rs: tags of `run` read by their Vars (#1246).

use super::*;

/// An interpreter whose `#app/id` and `#app/none` tags read with
/// `app.readers/read-id` and `app.readers/read-none`.
fn interpreter() -> Interp {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let vars = [("app/id", "read-id"), ("app/none", "read-none")]
        .map(|(tag, var)| (tag.to_owned(), Name::qualified("app.readers", var)));
    it.declare_data_readers(vars.into_iter().collect());
    it
}

/// The defining forms of the data readers, ahead of `body`.
fn with_readers(body: &str) -> String {
    format!(
        "(ns app.readers)\n\
         (defn read-id [v] (list 'quote (vec (reverse v))))\n\
         (defn read-none [_] nil)\n\
         (ns app.main)\n{body}"
    )
}

/// What `text` printed, or its error message.
fn run(text: &str) -> String {
    let mut it = interpreter();
    match it.eval_file("main.clj", text) {
        Ok(_) => it.take_output(),
        Err(error) => error.msg,
    }
}

#[test]
fn a_tag_reads_through_a_var_defined_by_an_earlier_form() {
    let text = with_readers("(prn #app/id [1 2 3])\n(prn '#app/id [4 5])\n(prn `(f #app/id [6]))");
    assert_eq!(
        run(&text),
        "[3 2 1]\n(quote [5 4])\n(app.main/f (quote [6]))\n"
    );
}

#[test]
fn a_tag_inside_a_function_reads_once_when_the_file_is_read() {
    let text = with_readers("(defn ids [] #app/id [:a :b])\n(prn (ids) (ids))");
    assert_eq!(run(&text), "[:b :a] [:b :a]\n");
}

#[test]
fn a_tag_before_its_var_is_defined_is_e0047() {
    let message = run("(prn #app/id [1])\n(ns app.readers)\n(defn read-id [v] v)");
    assert!(message.contains("não está definido"), "{message}");
}

#[test]
fn a_nil_result_is_e0047() {
    let message = run(&with_readers("(prn #app/none 1)"));
    assert!(message.contains("retornou nil"), "{message}");
}

#[test]
fn an_unregistered_tag_stays_unknown() {
    let message = run(&with_readers("(prn #other/tag 1)"));
    assert!(message.contains("nenhuma função de leitura"), "{message}");
}

#[test]
fn a_file_without_tags_reads_once() {
    assert_eq!(run("(prn (+ 1 2))"), "3\n");
}
