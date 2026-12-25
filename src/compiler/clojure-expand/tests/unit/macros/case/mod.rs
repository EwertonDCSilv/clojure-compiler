//! Unit tests for case.rs: each expansion is the one `macroexpand-1` prints
//! on the pinned Clojure 1.12.5 JVM, with the local named `G__1`.

use super::*;

fn expanded(source: &str) -> Option<String> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let mut counter = 0;
    let mut gensym = |prefix: &str| {
        counter += 1;
        format!("{prefix}{counter}")
    };
    expand(&items[1..], form.span, &mut gensym).map(|form| form.node.to_string())
}

const THROW: &str = "(throw (java.lang.IllegalArgumentException. \
                     (clojure.core/str \"No matching clause: \" G__1)))";

#[test]
fn int_tests_build_an_int_table() {
    assert_eq!(
        expanded("(case a 1 b c)").unwrap(),
        "(clojure.core/let [G__1 a] (case* G__1 0 0 c {1 [1 b]} :compact :int))"
    );
    assert_eq!(
        expanded("(case a 1 x -7 y 1000000 z)").unwrap(),
        format!(
            "(clojure.core/let [G__1 a] (case* G__1 5 3 {THROW} \
             {{0 [1 x], 2 [1000000 z], 3 [-7 y]}} :compact :int))"
        )
    );
}

#[test]
fn list_tests_add_one_entry_per_constant() {
    assert_eq!(
        expanded("(case a (1 2) :low 3 :mid)").unwrap(),
        format!(
            "(clojure.core/let [G__1 a] (case* G__1 0 0 {THROW} \
             {{1 [1 :low], 2 [2 :low], 3 [3 :mid]}} :compact :int))"
        )
    );
}

#[test]
fn hashed_tests_carry_a_skip_check_operand() {
    assert_eq!(
        expanded("(case a :k 1 :j 2)").unwrap(),
        format!(
            "(clojure.core/let [G__1 a] (case* G__1 0 0 {THROW} \
             {{1013911026 [:j 2], 1013911217 [:k 1]}} :compact :hash-identity nil))"
        )
    );
    assert_eq!(
        expanded("(case a nil 1 true 2 \\c 3 d)").unwrap(),
        "(clojure.core/let [G__1 a] (case* G__1 0 0 d \
         {0 [nil 1], 99 [\\c 3], 1231 [true 2]} :compact :hash-equiv nil))"
    );
}

#[test]
fn colliding_tests_merge_into_a_condp() {
    assert_eq!(
        expanded("(case a \"Aa\" 1 \"BB\" 2 d)").unwrap(),
        "(clojure.core/let [G__1 a] (case* G__1 0 0 d {2112 [2112 (clojure.core/condp \
         clojure.core/= G__1 (quote \"Aa\") 1 (quote \"BB\") 2 d)]} :compact :hash-equiv #{2112}))"
    );
}

#[test]
fn no_clause_binds_the_local_around_the_default() {
    assert_eq!(
        expanded("(case a d)").unwrap(),
        "(clojure.core/let [G__1 a] d)"
    );
    assert_eq!(
        expanded("(case a)").unwrap(),
        format!("(clojure.core/let [G__1 a] {THROW})")
    );
    assert_eq!(expanded("(case)"), None);
}

#[test]
fn an_unhashed_test_falls_back_to_a_chain() {
    assert_eq!(
        expanded("(case a 1701411834604692317316873037158841057270N x d)").unwrap(),
        "(clojure.core/let [G__1 a] (if (clojure.core/= G__1 \
         (quote 1701411834604692317316873037158841057270N)) x d))"
    );
}

#[test]
fn exact_number_tests_dispatch_on_the_jvm_hash_of_their_value() {
    assert_eq!(
        expanded("(case a 2/4 x 1N z 2.50M w 1e3M v d)").unwrap(),
        "(clojure.core/let [G__1 a] (case* G__1 0 0 d \
         {1 [1N z], 3 [1/2 x], 28 [1E+3M v], 7752 [2.50M w]} :compact :hash-equiv nil))"
    );
    assert_eq!(
        expanded("(case a 1N x 4/2 y d)").unwrap(),
        "(clojure.core/let [G__1 a] (case* G__1 0 0 d {1 [1 x], 2 [2 y]} :compact :int))"
    );
}

#[test]
fn equal_exact_numbers_are_duplicate_constants() {
    assert_eq!(expanded("(case a 1.0M x 1.00M y d)"), None);
    assert_eq!(expanded("(case a 1 x 1N y d)"), None);
    assert_eq!(expanded("(case a 1/2 x 2/4 y d)"), None);
}

/// Code, message and spanned source text of the error of `source`'s call.
fn failure(source: &str) -> (String, String, String) {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    let diagnostic = error(&items[1..], form.span);
    let span = diagnostic.span.expect("span");
    let text = source[span.start as usize..span.end as usize].to_string();
    (diagnostic.code.to_string(), diagnostic.message, text)
}

#[test]
fn a_repeated_constant_stays_unexpanded_as_on_the_jvm() {
    assert_eq!(expanded("(case x 2 :a 2 :b :c)"), None);
    assert_eq!(expanded("(case x (1 2) :a 2 :b :c)"), None);
    assert_eq!(expanded("(case x [3] :a (7 [3]) :b)"), None);
    assert_eq!(
        failure("(case x (1 2) :a 2 :b :c)"),
        (
            "E0117".to_string(),
            "constante de teste duplicada no case: 2".to_string(),
            "2".to_string()
        )
    );
}

#[test]
fn a_call_without_an_expression_reports_the_whole_call() {
    assert_eq!(expanded("(case)"), None);
    assert_eq!(
        failure("(case)"),
        (
            "E0117".to_string(),
            "case requer uma expressão".to_string(),
            "(case)".to_string()
        )
    );
    assert!(expanded("(case x 1 :a 2 :b :c)").is_some());
}
