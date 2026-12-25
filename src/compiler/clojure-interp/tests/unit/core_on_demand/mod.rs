//! Unit tests for core_on_demand.rs: compiled-core definitions loaded on
//! first use (#1235).

use super::*;

/// The printed value of `source`, or its error message, evaluated in `interp`.
fn printed_in(interp: &mut Interp, source: &str) -> Result<String, String> {
    let value = interp.eval_file("t.clj", source).map_err(|e| e.msg)?;
    Ok(clojure_value::pr_str(&value))
}

fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

#[test]
fn a_core_name_loads_its_definition_and_the_helpers_it_reaches() {
    let mut interp = Interp::with_core().expect("core");
    let core = read(
        "(defn- helper [x] (* 10 x))
         (defn scaled [x] (helper x))
         (defn unused [] (no-such-fn))",
    );
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    assert_eq!(
        printed_in(&mut interp, "[(scaled 2) (clojure.core/scaled 3)]"),
        Ok("[20 30]".to_string())
    );
    assert_eq!(interp.support("helper"), Support::Value);
    assert_eq!(interp.support("unused"), Support::Absent);
}

#[test]
fn an_excluded_or_undefined_name_stays_unresolved() {
    let mut interp = Interp::with_core().expect("core");
    let core = read("(defn scaled [x] (* 10 x))");
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    assert_eq!(
        printed_in(
            &mut interp,
            "(ns a (:refer-clojure :exclude [scaled])) (scaled 1)"
        ),
        Err("símbolo não resolvido: scaled".to_string())
    );
    assert_eq!(
        printed_in(&mut interp, "(missing 1)"),
        Err("símbolo não resolvido: missing".to_string())
    );
}

#[test]
fn the_interpreter_s_own_definitions_are_not_replaced() {
    let mut interp = Interp::with_core().expect("core");
    let core = read("(defn inc [x] :replaced) (defn uses-inc [x] (inc x))");
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    assert_eq!(printed_in(&mut interp, "(uses-inc 1)"), Ok("2".to_string()));
}

#[test]
fn the_index_holds_defining_forms_only_and_the_last_definition_wins() {
    let core = read("(declare a) (defn a [] 1) (def b 2) (defn a [] 3) (comment x)");
    let definitions = CompiledDefinitions::new(&core);
    assert!(definitions.defines("a") && definitions.defines("b"));
    assert!(!definitions.defines("comment"));
    assert_eq!(definitions.reachable("a", |_| false).len(), 2);
}

#[test]
fn a_user_definition_does_not_hide_a_core_helper() {
    let mut interp = Interp::with_core().expect("core");
    let core = read("(defn- helper [x] (* 10 x)) (defn scaled [x] (helper x))");
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    let source = "(defn helper [x] (scaled x)) (helper 2)";
    assert_eq!(printed_in(&mut interp, source), Ok("20".to_string()));
}

#[test]
fn a_core_definition_loads_while_the_namespace_excludes_its_defining_forms() {
    // schema.core excludes `defn` and `fn`; a core function it calls still
    // loads, since clojure.core declares no referrals (#1349).
    let mut interp = Interp::with_core().expect("core");
    let core = read("(defn scaled [x] (let [f (fn [y] (* 10 y))] (f x)))");
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    let source = "(ns s (:refer-clojure :exclude [defn fn let])) (scaled 2)";
    assert_eq!(printed_in(&mut interp, source), Ok("20".to_string()));
}

#[test]
fn resolving_a_core_name_loads_its_definition_first() {
    let mut interp = Interp::with_core().expect("core");
    let core = read("(defn scaled [x] (* 10 x))");
    interp.declare_compiled_definitions(Rc::new(CompiledDefinitions::new(&core)));
    assert_eq!(
        printed_in(
            &mut interp,
            "[(@(resolve 'scaled) 2) (@(resolve 'clojure.core/scaled) 3)]"
        ),
        Ok("[20 30]".to_string())
    );
}
