//! Unit tests for reachability.rs: which functions survive pruning.

use super::*;

/// The function names of `source` after analysis and pruning, sorted, and the
/// number of functions removed.
fn pruned(source: &str) -> (Vec<String>, usize) {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let mut program = crate::analyze(&forms).expect("analysis");
    let removed = prune_unreachable_functions(&mut program);
    let mut names: Vec<String> = program.functions.into_iter().map(|f| f.name).collect();
    names.sort();
    (names, removed)
}

/// Whether the pruned program of `source` keeps a function whose name ends
/// with `suffix`.
fn keeps(source: &str, suffix: &str) -> bool {
    pruned(source).0.iter().any(|name| name.ends_with(suffix))
}

#[test]
fn an_unreferenced_function_is_removed() {
    let (names, removed) = pruned("(defn used [] 1) (defn unused [] 2) (used)");
    assert_eq!(removed, 1);
    assert!(names
        .iter()
        .any(|name| name.ends_with("used") && !name.ends_with("unused")));
    assert!(!names.iter().any(|name| name.ends_with("unused")));
}

#[test]
fn calls_are_followed_transitively_and_cycles_terminate() {
    let source = "(defn c [] 3) (defn b [] (c)) (defn a [] (b)) \
                  (defn ping [n] (if (zero? n) 0 (pong (dec n)))) \
                  (defn pong [n] (ping n)) (a) (ping 2)";
    let (names, removed) = pruned(source);
    assert_eq!(removed, 0, "{names:?}");
}

#[test]
fn a_function_used_as_a_value_or_through_apply_is_kept() {
    assert!(keeps("(defn f [x] x) (defn g [h] (h 1)) (g f)", "__f"));
    assert!(keeps("(defn f [& xs] xs) (apply f [1 2])", "__f"));
    assert!(keeps("(defn f [x] x) (def table {:k f}) table", "__f"));
}

#[test]
fn a_closure_keeps_its_lambda_and_what_the_lambda_calls() {
    let source = "(defn inner [] 1) (defn outer [] (fn [] (inner))) ((outer))";
    let (names, removed) = pruned(source);
    assert_eq!(removed, 0, "{names:?}");
    let unused = "(defn inner [] 1) (defn outer [] (fn [] (inner))) 0";
    let (names, removed) = pruned(unused);
    assert!(names.is_empty(), "{names:?}");
    assert_eq!(removed, 3, "outer, its lambda and inner");
}

#[test]
fn global_initializers_and_registrations_are_roots() {
    assert!(keeps("(defn f [] 1) (def x (f))", "__f"));
    // A registered method stays without callers, and so does the dispatch
    // stub, which program initialization records for `.getMethod` (#1347).
    let multi = "(defmulti area :shape) (defmethod area :square [m] 1) 0";
    assert_eq!(pruned(multi).0, ["__method_0", "user__area"]);
    let called = "(defmulti area :shape) (defmethod area :square [m] 1) (area {})";
    assert!(keeps(called, "area"), "{:?}", pruned(called).0);
    let protocol = "(defprotocol P (m [x])) (extend-type Long P (m [x] x)) 0";
    let (names, _) = pruned(protocol);
    assert!(names.iter().any(|name| name.contains("m")), "{names:?}");
}

#[test]
fn a_redefined_name_keeps_only_the_reached_definition() {
    let source = "(ns a) (defn helper [] 1) (ns b) (defn helper [] 2) (b/helper)";
    let (names, removed) = pruned(source);
    assert_eq!(removed, 1, "{names:?}");
    assert!(names.iter().all(|name| name.starts_with("b")), "{names:?}");
}
