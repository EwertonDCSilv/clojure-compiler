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
fn embedded_namespaces_load_ahead_of_the_roots_and_add_only_missing_names() {
    let root = TempDir::new("builtin");
    root.write("lib/emb.clj", "(ns lib.emb) (def from :root)");
    let mut it = crate::test_support::with_core().unwrap();
    it.declare_source_roots(vec![root.0.clone()]);
    let builtins = HashMap::from([
        ("lib.emb", "(ns lib.emb) (def from :embedded)"),
        (
            "clojure.string",
            "(ns clojure.string) (defn join [& _] :replaced) (defn extra [] :added)",
        ),
    ]);
    it.declare_builtin_namespaces(Rc::new(builtins));
    let source = "(ns main (:require [lib.emb :as e] [clojure.string :as s])) \
                  [e/from (s/join \",\" [1 2]) (s/extra)]";
    let value = it.eval_file("main.clj", source).unwrap();
    assert_eq!(clojure_value::pr_str(&value), "[:embedded \"1,2\" :added]");
}

#[test]
fn a_qualified_reference_loads_an_embedded_namespace_once() {
    let mut it = crate::test_support::with_core().unwrap();
    let builtins = HashMap::from([(
        "lib.lazy",
        "(ns lib.lazy) (def loads (atom 0)) (swap! loads inc) (defn f [] :f)",
    )]);
    it.declare_builtin_namespaces(Rc::new(builtins));
    let value = it
        .eval_file(
            "main.clj",
            "[(lib.lazy/f) (lib.lazy/f) @lib.lazy/loads (str *ns*)]",
        )
        .unwrap();
    assert_eq!(clojure_value::pr_str(&value), "[:f :f 1 \"user\"]");
    assert_eq!(
        it.eval_file("main.clj", "(lib.none/g)").unwrap_err().msg,
        "símbolo não resolvido: lib.none/g"
    );
}

#[test]
fn an_embedded_namespace_that_fails_reports_its_name() {
    let mut it = crate::test_support::with_core().unwrap();
    let builtins = HashMap::from([("lib.bad", "(ns lib.bad) (no-such-fn)")]);
    it.declare_builtin_namespaces(Rc::new(builtins));
    let error = it
        .eval_file("main.clj", "(ns main (:require lib.bad))")
        .unwrap_err();
    assert_eq!(error.msg, "símbolo não resolvido: no-such-fn");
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

#[test]
fn embedded_clojure_set_gives_the_jvm_results() {
    let mut it = crate::test_support::with_core().unwrap();
    let set = include_str!("../../../../../stdlib/clojure/set.clj");
    it.declare_builtin_namespaces(Rc::new(HashMap::from([("clojure.set", set)])));
    let source = "[(clojure.set/union #{3 1} nil #{2 1}) \
                  (clojure.set/difference #{1 2 3} #{2} #{9}) \
                  (clojure.set/intersection #{3 2 1} #{1 3}) \
                  (clojure.set/union) (clojure.set/difference #{1}) \
                  (clojure.set/union nil nil) \
                  (clojure.set/union (keys {:a 1}) (keys {:b 2}))]";
    let value = it.eval_file("main.clj", source).unwrap();
    assert_eq!(
        clojure_value::pr_str(&value),
        "[#{1 3 2} #{1 3} #{1 3} #{} #{1} nil (:b :a)]"
    );
}

#[test]
fn a_form_evaluated_with_aliases_expands_an_aliased_core_macro() {
    // The build evaluates a macro body after `(alias 'c 'clojure.core)`
    // through this path (#1255).
    let mut interp = crate::test_support::with_core().expect("core");
    interp.eval_source("t", "(ns al)").expect("ns");
    interp.declare_alias("c", "clojure.core");
    let form = clojure_reader::read_all(0, "(defn m [x] (c/and x (c/inc x)))")
        .expect("reader")
        .remove(0);
    interp.eval_top_with_aliases(&form).expect("defn");
    let value = interp.eval_source("t", "(m 2)").expect("call");
    assert_eq!(clojure_value::pr_str(&value), "3");
    let plain = clojure_reader::read_all(0, "(defn n [x] (c/and x 1))")
        .expect("reader")
        .remove(0);
    interp.eval_top(&plain).expect("defn");
    assert!(
        interp.eval_source("t", "(n 2)").is_err(),
        "without the aliases c/and is unresolved"
    );
}

/// The printed value of `source` run with the source root `root`.
fn printed_with_root(root: &TempDir, source: &str) -> String {
    let mut it = crate::test_support::with_core().unwrap();
    it.declare_source_roots(vec![root.0.clone()]);
    clojure_value::pr_str(&it.eval_file("main.clj", source).unwrap())
}

#[test]
fn with_roots_requiring_an_unknown_namespace_throws_file_not_found() {
    let root = TempDir::new("missing");
    let source = "(try (require (symbol \"no.such-lib\")) \
                  (catch java.io.FileNotFoundException e (.getMessage e)))";
    assert_eq!(
        printed_with_root(&root, source),
        "\"Could not locate no/such_lib__init.class, no/such_lib.clj or no/such_lib.cljc \
         on classpath. Please check that namespaces with dashes use underscores in the \
         Clojure file name.\""
    );
}

#[test]
fn with_roots_requiring_a_loaded_or_provided_namespace_returns_nil() {
    let root = TempDir::new("known");
    root.write("lib/empty.clj", "(ns lib.empty)");
    let source = "(ns m) (defn f [] 1) (ns n) \
                  [(require 'lib.empty) (require 'lib.empty) (require 'm) \
                   (require 'clojure.string :reload) (require 'n)]";
    assert_eq!(printed_with_root(&root, source), "[nil nil nil nil nil]");
}

#[test]
fn file_binding_follows_required_sources_and_restores_the_caller() {
    let root = TempDir::new("file-binding");
    root.write("demo/helper.clj", "(ns demo.helper) (def source *file*)");
    let mut it = Interp::new();
    it.declare_source_roots(vec![root.0.clone()]);
    let value = it
        .eval_file(
            "entry.clj",
            "(ns entry (:require [demo.helper :as h])) [h/source *file*]",
        )
        .unwrap();
    let helper = root.0.join("demo/helper.clj");
    assert_eq!(
        value,
        Value::Vector(
            vec![
                Value::str(helper.to_string_lossy().into_owned()),
                Value::str("entry.clj")
            ]
            .into()
        )
    );
    assert!(it.eval_file("broken.clj", "unbound-source-name").is_err());
    assert_eq!(it.get_global("*file*"), Some(&Value::str("NO_SOURCE_FILE")));
}

#[test]
fn a_qualified_embedded_reader_wins_over_the_core_reader() {
    let mut it = crate::test_support::with_core().unwrap();
    it.declare_builtin_namespaces(Rc::new(HashMap::from([(
        "clojure.edn",
        "(ns clojure.edn) (defn read-string [opts text] [opts text])",
    )])));
    let value = it
        .eval_source("test", "(clojure.edn/read-string {} \"#app/id 42\")")
        .unwrap();
    assert_eq!(clojure_value::pr_str(&value), "[{} \"#app/id 42\"]");
}
