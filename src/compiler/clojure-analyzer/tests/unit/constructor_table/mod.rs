//! Unit tests for constructor_table.rs.

use super::*;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

#[test]
fn records_and_deftype_factories_get_entries() {
    let deftypes = HashMap::from([("T".to_string(), "a.b_c.T".to_string())]);
    let entries = table_entries(
        &forms("(ns a.b-c) (defrecord R [x y]) (defn ->T [v] v) (defn ->U [w] w) (ns d) (defn ->T [] 1)"),
        &deftypes,
    );
    assert_eq!(
        entries[":R"],
        "{:name \"a.b_c.R\" :arity 2 :new a.b-c/->R :record true}"
    );
    assert_eq!(
        entries["(quote a.b_c.T)"],
        "{:name \"a.b_c.T\" :arity 1 :new a.b-c/->T :record false}"
    );
    assert_eq!(
        entries.len(),
        2,
        "->U is no deftype and d/->T is another namespace's"
    );
}

#[test]
fn deftype_of_requires_the_factory_prefix_and_namespace() {
    let deftypes = HashMap::from([("T".to_string(), "a.T".to_string())]);
    assert_eq!(deftype_of("->T", "a", &deftypes), Some("T"));
    assert_eq!(deftype_of("T", "a", &deftypes), None);
    assert_eq!(deftype_of("->T", "b", &deftypes), None);
}

#[test]
fn the_source_defines_the_table_function() {
    let source = table_source(&forms("(defrecord R [])"), &HashMap::new());
    assert_eq!(
        source,
        "(defn __cljn-constructor-table [] {:R {:name \"user.R\" :arity 0 :new user/->R :record true}})\n"
    );
}
