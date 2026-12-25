//! Unit tests for reify.rs.

use super::*;
use clojure_syntax::Form;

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
    let Form::Symbol(head) = &items[0].node else {
        panic!("symbol head")
    };
    expand(&head.name, &items[1..], form.span, &mut gensym).map(|f| f.node.to_string())
}

#[test]
fn a_reduce_init_reify_is_a_host_object_holding_its_method() {
    assert_eq!(
        expanded("(reify clojure.lang.IReduceInit (reduce [_ f init] (f init s)))").unwrap(),
        "(clojure.core/__cljn-host-object (quote clojure.lang.IReduceInit) \
         [(clojure.core/fn [f init] (f init s))])"
    );
    assert_eq!(
        expanded("(reify IReduceInit (reduce [_ f init] init))").unwrap(),
        "(clojure.core/__cljn-host-object (quote clojure.lang.IReduceInit) [(clojure.core/fn [f init] init)])"
    );
}

#[test]
fn a_method_using_this_reads_the_object_from_a_cell() {
    assert_eq!(
        expanded("(reify clojure.lang.IReduceInit (reduce [this f init] (f init this)))").unwrap(),
        "(let* [cell__1__auto__ (clojure.core/atom nil)] (clojure.core/reset! cell__1__auto__ \
         (clojure.core/__cljn-host-object (quote clojure.lang.IReduceInit) \
         [(clojure.core/fn [f init] (let* [this (clojure.core/deref cell__1__auto__)] (f init this)))])))"
    );
}

#[test]
fn the_unsupported_message_names_the_interface() {
    let form = clojure_reader::read_all(0, "(reify java.lang.Runnable (run [_] 1))")
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    assert_eq!(
        unsupported_message(&items[1..]),
        "reify não suportado para java.lang.Runnable: só protocolos do programa, Object e \
         Counted, ILookup, Indexed, Seqable, IFn, Fn, IDeref, IHashEq ou IReduceInit \
         de clojure.lang"
    );
    assert!(unsupported_message(&[]).contains("(nenhuma)"));
}

#[test]
fn other_interfaces_and_shapes_are_left_alone() {
    assert_eq!(
        expanded("(reify clojure.lang.IReduce (reduce [_ f] 1))"),
        None
    );
    assert_eq!(
        expanded("(reify clojure.lang.IReduceInit (reduce [_ f] 1))"),
        None
    );
    assert_eq!(
        expanded("(reify clojure.lang.IReduceInit (seq [_] nil))"),
        None
    );
    assert_eq!(
        expanded("(reify clojure.lang.IReduceInit (reduce [_ f i] i) (reduce [_ f i] i))"),
        None
    );
    assert_eq!(expanded("(reify java.lang.Runnable (run [_] 1))"), None);
    assert_eq!(expanded("(reify)"), None);
}

#[test]
fn reify_star_shares_the_reify_lowering() {
    assert_eq!(
        expanded("(reify* [clojure.lang.IReduceInit] (reduce [this f init] (f init this)))"),
        expanded("(reify clojure.lang.IReduceInit (reduce [this f init] (f init this)))")
    );
    assert!(expanded("(reify* [clojure.lang.IReduceInit] (reduce [_ f init] init))").is_some());
}

#[test]
fn unsupported_reify_star_shapes_are_left_alone() {
    for source in [
        "(reify* clojure.lang.IReduceInit (reduce [_ f init] init))",
        "(reify* [] (reduce [_ f init] init))",
        "(reify* [clojure.lang.IReduceInit java.lang.Runnable] (reduce [_ f init] init))",
        "(reify* [java.lang.Runnable] (run [_] 1))",
        "(reify* [clojure.lang.IReduceInit] (reduce [_ f] f))",
        "(reify*)",
    ] {
        assert_eq!(expanded(source), None, "{source}");
    }
}

#[test]
fn the_reify_star_message_names_the_interface_vector() {
    let form = clojure_reader::read_all(0, "(reify* [java.lang.Runnable] (run [_] 1))")
        .expect("reader")
        .remove(0);
    let Form::List(items) = &form.node else {
        panic!("call")
    };
    assert_eq!(
        star_unsupported_message(&items[1..]),
        "reify* não suportado para [java.lang.Runnable]: só [clojure.lang.IReduceInit] com \
         (reduce [this f init] ...)"
    );
}

#[test]
fn destructured_method_parameters_of_any_reify_move_into_an_inner_let() {
    let form = expanded("(reify P (m [_ {:keys [a]}] a))").expect("rewritten");
    assert!(
        form.starts_with("(reify P (m [_ ") && form.contains("(clojure.core/let [{:keys [a]} "),
        "{form}"
    );
    assert_eq!(expanded("(reify P (m [_ a] a))"), None);
    assert_eq!(expanded("(reify* [P] (m [_ {:keys [a]}] a))"), None);
}
