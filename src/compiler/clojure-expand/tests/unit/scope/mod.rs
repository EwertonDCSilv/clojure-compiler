//! Unit tests for scope.rs.

use super::*;
use crate::LexicalView;
use clojure_span::{SourceMap, Spanned};

fn read(source: &str) -> Vec<SForm> {
    let mut sources = SourceMap::new();
    let id = sources.add("scope.clj", source);
    clojure_reader::read_all(id, source).expect("valid test source")
}

/// Records the locals visible at every symbol it rewrites.
#[derive(Default)]
struct Probe {
    seen: Vec<(String, bool)>,
}

impl ScopedRewrite for Probe {
    fn rewrite(&mut self, form: SForm, scope: &mut LexicalScope) -> SForm {
        match &form.node {
            Form::Symbol(name) if name.name.starts_with('?') => {
                let local = name.name.trim_start_matches('?');
                self.seen.push((local.to_owned(), scope.is_local(local)));
                form
            }
            Form::List(items) => {
                let mut items = items.clone();
                let operands = items.split_off(1);
                let head = items.first().and_then(|h| match h.node.strip_meta() {
                    Form::Symbol(n) => binder(&n.name),
                    _ => None,
                });
                items.extend(rewrite_operands(head, operands, scope, self));
                Spanned::new(Form::List(items), form.span)
            }
            Form::Vector(items) => {
                let items = items
                    .iter()
                    .cloned()
                    .map(|i| self.rewrite(i, scope))
                    .collect();
                Spanned::new(Form::Vector(items), form.span)
            }
            _ => form,
        }
    }
}

/// `(local, visible)` for every `?local` probe in `source`, in visiting order.
fn probes(source: &str) -> Vec<(String, bool)> {
    let mut probe = Probe::default();
    let mut scope = LexicalScope::default();
    for form in read(source) {
        probe.rewrite(form, &mut scope);
    }
    assert_eq!(scope.depth(), 0, "every binder restores the scope");
    probe.seen
}

fn visible(name: &str) -> (String, bool) {
    (name.to_owned(), true)
}

fn hidden(name: &str) -> (String, bool) {
    (name.to_owned(), false)
}

#[test]
fn patterns_bind_symbols_vector_items_map_keys_and_as_names() {
    let forms = read("[a [b & c] {d :d :keys [e f/g :h] :strs [i] :as j :or {e 1}} & k]");
    assert_eq!(
        pattern_names(&forms[0]),
        ["a", "b", "c", "d", "e", "g", "h", "i", "j", "k"]
    );
}

#[test]
fn let_bindings_are_sequential_and_the_body_sees_all_of_them() {
    assert_eq!(
        probes("(let [a ?b b ?a] ?a ?b) ?a"),
        [
            hidden("b"),
            visible("a"),
            visible("a"),
            visible("b"),
            hidden("a")
        ]
    );
}

#[test]
fn fn_parameters_and_its_own_name_are_visible_in_each_arity() {
    assert_eq!(
        probes("(fn self ([x] ?x ?self ?y) ([y] ?y)) ?x"),
        [
            visible("x"),
            visible("self"),
            hidden("y"),
            visible("y"),
            hidden("x")
        ]
    );
}

#[test]
fn defn_skips_its_name_doc_and_attributes() {
    assert_eq!(
        probes("(defn f \"doc\" {:a 1} [x] ?x ?f)"),
        [visible("x"), hidden("f")]
    );
}

#[test]
fn defmethod_dispatch_is_outside_the_parameters() {
    assert_eq!(
        probes("(defmethod m ?x [x] ?x)"),
        [hidden("x"), visible("x")]
    );
}

#[test]
fn letfn_names_are_visible_in_every_function_and_the_body() {
    assert_eq!(
        probes("(letfn [(f [x] ?g ?x) (g [] ?f)] ?f ?x)"),
        [
            visible("g"),
            visible("x"),
            visible("f"),
            visible("f"),
            hidden("x")
        ]
    );
}

#[test]
fn catch_records_and_methods_bind_their_names() {
    assert_eq!(
        probes("(catch E e ?e) (defrecord R [a] P (m [this] ?a ?this)) (reify P (m [s] ?s))"),
        [visible("e"), visible("a"), visible("this"), visible("s")]
    );
}

#[test]
fn malformed_binders_keep_the_enclosing_scope() {
    assert_eq!(probes("(let x ?x) (catch E) (defmethod m)"), [hidden("x")]);
}

#[test]
fn names_list_each_binding_innermost_last_until_restored() {
    let mut scope = LexicalScope::default();
    scope.bind("a");
    let mark = scope.depth();
    scope.bind("b");
    scope.bind("a");
    assert_eq!(scope.names().collect::<Vec<_>>(), ["a", "b", "a"]);
    scope.restore(mark);
    assert_eq!(scope.names().collect::<Vec<_>>(), ["a"]);
}
