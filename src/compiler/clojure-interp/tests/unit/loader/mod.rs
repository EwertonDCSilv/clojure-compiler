//! Unit tests for loader.rs.

use super::*;

/// A directory removed when dropped, below the system temporary directory.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!("cljn-loader-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_namespace_maps_to_a_path_with_underscores() {
    assert_eq!(lib_path("app.text-util"), PathBuf::from("app/text_util"));
    assert_eq!(lib_path("core"), PathBuf::from("core"));
}

#[test]
fn the_first_root_holding_the_namespace_wins_and_cljc_is_found() {
    let first = TempDir::new("first");
    let second = TempDir::new("second");
    second.write("app/a.clj", "");
    second.write("app/b.cljc", "");
    first.write("app/a.clj", "");
    let roots = vec![first.0.clone(), second.0.clone()];
    assert_eq!(lib_file(&roots, "app.a"), Some(first.0.join("app/a.clj")));
    assert_eq!(lib_file(&roots, "app.b"), Some(second.0.join("app/b.cljc")));
    assert_eq!(lib_file(&roots, "app.missing"), None);
    assert_eq!(lib_file(&[], "app.a"), None);
}

#[test]
fn requiring_loads_a_namespace_once_and_restores_the_caller() {
    let root = TempDir::new("once");
    root.write(
        "lib/count.clj",
        "(ns lib.count) (def loads (atom 0)) (swap! loads inc) (defn twice [x] (* 2 x))",
    );
    let mut it = crate::test_support::with_core().unwrap();
    it.declare_source_roots(vec![root.0.clone()]);
    let source = "(ns main (:require [lib.count :as c])) (require 'lib.count) \
                  (defn twice [x] (+ x x 1)) \
                  [(deref c/loads) (c/twice 5) (twice 5) (str *ns*) ::c/k]";
    let value = it.eval_file("main.clj", source).unwrap();
    assert_eq!(
        clojure_value::pr_str(&value),
        "[1 10 11 \"main\" :lib.count/k]"
    );
}

#[test]
fn without_roots_a_require_loads_nothing() {
    let mut it = crate::test_support::with_core().unwrap();
    let value = it
        .eval_file("main.clj", "(ns main (:require [lib.none :as n])) :ok")
        .unwrap();
    assert_eq!(
        value,
        Value::Keyword(clojure_syntax::Name::simple("ok").into())
    );
}

#[test]
fn aliased_symbols_are_qualified_outside_quote() {
    let aliases: HashMap<String, String> =
        [("str".to_string(), "clojure.string".to_string())].into();
    let form =
        &clojure_reader::read_all(0, "(f str/join {:k [str/x]} 'str/y Math/abs str)").unwrap()[0];
    assert_eq!(
        qualify_aliases(form, &aliases).node.to_string(),
        "(f clojure.string/join {:k [clojure.string/x]} (quote str/y) Math/abs str)"
    );
}

#[test]
fn prefix_lists_and_alias_calls_name_namespaces() {
    let mut it = crate::test_support::with_core().unwrap();
    let source = "(ns main (:require [clojure [string :as s]])) \
                  (alias 'w 'clojure.walk) \
                  [(s/upper-case \"ok\") ::w/k (sort (keys (ns-aliases 'main)))]";
    let value = it.eval_file("main.clj", source).unwrap();
    assert_eq!(
        clojure_value::pr_str(&value),
        "[\"OK\" :clojure.walk/k (s w)]"
    );
}

#[test]
fn alias_rejects_a_non_symbol() {
    let mut it = crate::test_support::with_core().unwrap();
    let error = it
        .eval_file("main.clj", "(alias \"w\" 'clojure.walk)")
        .unwrap_err();
    assert!(
        error.msg.contains("alias requer dois símbolos"),
        "{}",
        error.msg
    );
}
