//! Compiled-core names and interpreters of a build session.

use super::{public_definitions, BuildSession};
use clojure_span::SourceMap;
use clojure_syntax::SForm;
use clojure_value::pr_str;
use std::collections::HashSet;

/// Reads `text` as one source file.
fn read(text: &str) -> Vec<SForm> {
    let mut sources = SourceMap::default();
    let id = sources.add("core.clj", text);
    clojure_reader::read_all(id, text).unwrap()
}

fn names(text: &str) -> HashSet<String> {
    public_definitions(&read(text))
}

#[test]
fn public_definitions_list_each_defining_form() {
    let core = "(defn a [] 1) (def b 2) (defmacro c [] 3) (defmulti d identity) \
                (defonce e 5) (def ^:dynamic *f* 6) (defn ^:inline g [] 7)";
    let expected = ["a", "b", "c", "d", "e", "*f*", "g"];
    assert_eq!(
        names(core),
        expected.iter().map(|n| n.to_string()).collect()
    );
}

#[test]
fn private_implementation_and_other_forms_are_left_out() {
    let core = "(defn- h [] 1) (def ^:private i 2) (def ^{:private true} j 3) \
                (def ^{:private false} k 4) (defn __impl [] 5) (defmethod d :x [_] 6) \
                (comment (defn l [])) (clojure.core/defn m []) (def) (def n/o 1) 7";
    assert_eq!(names(core), ["k".to_string()].into_iter().collect());
}

#[test]
fn interpreters_resolve_the_compiled_core() {
    let session = BuildSession::new(&read("(defn only-compiled [] 1)"), Vec::new());
    let mut interp = session.interpreter().unwrap();
    let resolved = interp
        .eval_source("t", "(resolve 'clojure.core/only-compiled)")
        .unwrap();
    assert_eq!(pr_str(&resolved), "#'clojure.core/only-compiled");
    let mut plain = BuildSession::default().interpreter().unwrap();
    let missing = plain.eval_source("t", "(resolve 'only-compiled)").unwrap();
    assert_eq!(pr_str(&missing), "nil");
}

#[test]
fn interpreters_share_the_generated_name_counter() {
    let session = BuildSession::default();
    let first = session
        .interpreter()
        .unwrap()
        .eval_source("t", "(gensym)")
        .unwrap();
    let second = session
        .interpreter()
        .unwrap()
        .eval_source("t", "(gensym)")
        .unwrap();
    assert_ne!(pr_str(&first), pr_str(&second));
}

#[test]
fn script_roots_are_the_flagged_paths_then_the_entry_directory() {
    use super::script_source_roots;
    use std::path::PathBuf;
    let args: Vec<String> = ["--main", "--source-path", "lib", "--source-path", "vendor"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        script_source_roots("app/main.clj", &args),
        [
            PathBuf::from("lib"),
            PathBuf::from("vendor"),
            PathBuf::from("app")
        ]
    );
    assert_eq!(script_source_roots("main.clj", &[]), [PathBuf::from("")]);
}

#[test]
fn interpreted_builtins_are_the_clojure_namespaces_only() {
    let builtins = super::interpreted_builtins();
    assert!(builtins.contains_key("clojure.string"));
    assert!(!builtins.contains_key("cljn.io"));
    assert!(builtins.keys().all(|name| name.starts_with("clojure.")));
}
