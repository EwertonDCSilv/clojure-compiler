//! Unit tests for var.rs: Vars, namespaces, atoms and delays (#1194, #1195,
//! #1196, #1237).

use crate::{pr_str, print_str, AtomCell, CellKind, DelayCell, Namespace, Value, Var};
use clojure_syntax::Name;
use std::rc::Rc;

/// A Var `demo/x` with root `root`.
fn var(root: Option<Value>) -> Rc<Var> {
    let ns = Rc::new(Namespace {
        name: "demo".into(),
    });
    Rc::new(Var::new(ns, "x", root))
}

#[test]
fn a_named_var_prints_qualified_and_carries_ns_and_name_metadata() {
    let v = var(Some(Value::Int(1)));
    assert_eq!(v.qualified_name(), "demo/x");
    assert_eq!(pr_str(&Value::Var(Rc::clone(&v))), "#'demo/x");
    let meta = Value::Var(Rc::clone(&v)).meta();
    let Value::Map(entries) = meta else {
        panic!("map")
    };
    assert_eq!(
        entries.to_vec()[1],
        (
            Value::keyword(Name::simple("name")),
            Value::symbol(Name::simple("x"))
        )
    );
    assert!(!v.is_anonymous());
    assert_eq!(Value::Var(Rc::clone(&v)).type_name(), "var");
}

#[test]
fn thread_bindings_shadow_the_root_innermost_first() {
    let v = var(Some(Value::Int(1)));
    assert!(!v.is_thread_bound());
    v.frames.borrow_mut().push(Value::Int(2));
    v.frames.borrow_mut().push(Value::Int(3));
    assert_eq!(v.value(), Some(Value::Int(3)));
    assert!(v.is_thread_bound());
    v.frames.borrow_mut().clear();
    assert_eq!(v.value(), Some(Value::Int(1)));
}

#[test]
fn an_unbound_var_is_bound_only_by_a_thread_binding() {
    let v = var(None);
    assert!(!v.is_bound());
    assert_eq!(v.value(), None);
    v.frames.borrow_mut().push(Value::Nil);
    assert!(v.is_bound());
}

#[test]
fn an_anonymous_var_prints_unnamed_with_empty_metadata() {
    let v = Rc::new(Var::anonymous());
    assert!(v.is_anonymous());
    assert!(!v.is_bound());
    let value = Value::Var(Rc::clone(&v));
    assert_eq!(pr_str(&value), "#<Var: --unnamed-->");
    assert_eq!(value.meta(), Value::Map(crate::PMap::new()));
}

#[test]
fn vars_and_namespaces_compare_by_identity() {
    let (a, b) = (var(None), var(None));
    assert_eq!(Value::Var(Rc::clone(&a)), Value::Var(Rc::clone(&a)));
    assert_ne!(Value::Var(a), Value::Var(b));
    let ns = Rc::new(Namespace {
        name: "demo".into(),
    });
    let other = Rc::new(Namespace {
        name: "demo".into(),
    });
    assert_eq!(
        Value::Namespace(Rc::clone(&ns)),
        Value::Namespace(Rc::clone(&ns))
    );
    assert_ne!(Value::Namespace(Rc::clone(&ns)), Value::Namespace(other));
    assert_eq!(
        pr_str(&Value::Namespace(Rc::clone(&ns))),
        "#object[clojure.lang.Namespace \"demo\"]"
    );
    assert_eq!(print_str(&Value::Namespace(Rc::clone(&ns))), "demo");
    assert_eq!(Value::Namespace(ns).type_name(), "namespace");
}

#[test]
fn an_atom_has_metadata_and_a_volatile_prints_its_kind() {
    let atom = Value::Atom(Rc::new(AtomCell::new(
        CellKind::Atom,
        Value::Int(1),
        Value::Nil,
    )));
    assert_eq!(atom.meta(), Value::Nil);
    let volatile = Value::Atom(Rc::new(AtomCell::new(
        CellKind::Volatile,
        Value::Int(2),
        Value::Nil,
    )));
    assert_eq!(pr_str(&volatile), "#<volatile 2>");
}

#[test]
fn a_delay_is_pending_until_realized_and_a_future_is_realized() {
    let delay = Rc::new(DelayCell::delay(Value::Nil));
    assert!(!delay.is_realized());
    assert!(!delay.future);
    assert_eq!(
        pr_str(&Value::Delay(Rc::clone(&delay))),
        "#<delay :pending>"
    );
    *delay.value.borrow_mut() = Some(Value::Int(4));
    assert_eq!(pr_str(&Value::Delay(Rc::clone(&delay))), "#<delay 4>");
    let future = Rc::new(DelayCell::future(Value::str("x")));
    assert!(future.is_realized() && future.future);
    assert_eq!(pr_str(&Value::Delay(Rc::clone(&future))), "#<future \"x\">");
    assert_eq!(print_str(&Value::Delay(Rc::clone(&future))), "#<future x>");
    assert_eq!(
        Value::Delay(Rc::clone(&future)),
        Value::Delay(Rc::clone(&future))
    );
    assert_ne!(Value::Delay(future), Value::Delay(delay));
    assert_eq!(
        Value::Delay(Rc::new(DelayCell::delay(Value::Nil))).type_name(),
        "delay"
    );
}

#[test]
fn a_native_function_equals_only_itself() {
    let f = crate::NativeFn::new("f", |_| Ok(Value::Nil));
    assert_eq!(Value::Native(Rc::clone(&f)), Value::Native(Rc::clone(&f)));
    assert_ne!(
        Value::Native(f),
        Value::Native(crate::NativeFn::new("f", |_| Ok(Value::Nil)))
    );
}

#[test]
fn a_failed_future_is_realized_and_keeps_its_thunk() {
    let failed = Rc::new(DelayCell::failed_future(Value::Int(1)));
    assert!(failed.future && failed.is_realized());
    assert_eq!(*failed.thunk.borrow(), Some(Value::Int(1)));
    assert_eq!(pr_str(&Value::Delay(failed)), "#<future :failed>");
}
