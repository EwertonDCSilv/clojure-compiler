//! First-class Vars and namespace objects of the bootstrap interpreter (#1194).
//!
//! A [`Var`] is the binding of `ns/name`: its root value, or none while it is
//! unbound, its thread bindings (#1195), and its metadata map. A
//! [`Namespace`] is a namespace object, an [`AtomCell`] an atom or volatile
//! (#1196, #1237), and a [`DelayCell`] a delay or future (#1237).
//! They compare by identity, so the interpreter interns one of each per name
//! and every `(var x)`, `resolve` and `find-ns` of that name returns it.

use crate::Value;
use clojure_syntax::Name;
use std::cell::RefCell;
use std::rc::Rc;

/// A namespace object, `clojure.lang.Namespace` on the JVM.
pub struct Namespace {
    /// The namespace's name, such as `clojure.core`.
    pub name: Rc<str>,
}

/// A Var, `clojure.lang.Var` on the JVM.
pub struct Var {
    /// The namespace that owns the Var.
    pub namespace: Rc<Namespace>,
    /// The Var's simple name.
    pub name: Rc<str>,
    /// The root value, `None` while the Var is unbound.
    pub root: RefCell<Option<Value>>,
    /// The thread bindings, innermost last: `binding`, `with-bindings` and
    /// `with-local-vars` push one and pop it when their body ends.
    pub frames: RefCell<Vec<Value>>,
    /// The metadata map, or nil after `reset-meta!`. A named Var starts with `:ns`
    /// and `:name`, an anonymous one's is empty.
    pub meta: RefCell<Value>,
}

impl Var {
    /// A new Var `namespace/name` with root `root` and the metadata
    /// `{:ns namespace :name name}`.
    pub fn new(namespace: Rc<Namespace>, name: &str, root: Option<Value>) -> Var {
        let meta = Value::Map(crate::PMap::from_pairs(vec![
            (
                Value::keyword(Name::simple("ns")),
                Value::Namespace(Rc::clone(&namespace)),
            ),
            (
                Value::keyword(Name::simple("name")),
                Value::symbol(Name::simple(name)),
            ),
        ]));
        Var {
            namespace,
            name: name.into(),
            root: RefCell::new(root),
            frames: RefCell::new(Vec::new()),
            meta: RefCell::new(meta),
        }
    }

    /// A new unbound anonymous Var, as `with-local-vars` creates: no
    /// namespace name, no name and empty metadata.
    pub fn anonymous() -> Var {
        Var {
            namespace: Rc::new(Namespace { name: "".into() }),
            name: "".into(),
            root: RefCell::new(None),
            frames: RefCell::new(Vec::new()),
            meta: RefCell::new(Value::Map(crate::PMap::new())),
        }
    }

    /// Whether the Var is anonymous (see [`Var::anonymous`]).
    pub fn is_anonymous(&self) -> bool {
        self.name.is_empty()
    }

    /// The value the Var holds now: its innermost thread binding, else its
    /// root, or `None` while it is unbound.
    pub fn value(&self) -> Option<Value> {
        let frames = self.frames.borrow();
        frames
            .last()
            .cloned()
            .or_else(|| self.root.borrow().clone())
    }

    /// Whether the Var has a thread binding, as `thread-bound?` tests.
    pub fn is_thread_bound(&self) -> bool {
        !self.frames.borrow().is_empty()
    }

    /// Whether the Var holds a value, as `bound?` tests: a root or a thread
    /// binding.
    pub fn is_bound(&self) -> bool {
        self.is_thread_bound() || self.root.borrow().is_some()
    }

    /// The Var's qualified name, `ns/name`.
    pub fn qualified_name(&self) -> String {
        format!("{}/{}", self.namespace.name, self.name)
    }
}

/// Which reference an [`AtomCell`] is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellKind {
    /// An atom, `clojure.lang.Atom`: it has metadata and watches.
    Atom,
    /// A volatile, `clojure.lang.Volatile`, from `volatile!`.
    Volatile,
}

/// An atom or a volatile: a mutable value, with the atom's mutable metadata
/// (#1196) and watches (#1237).
pub struct AtomCell {
    /// Whether the cell is an atom or a volatile.
    pub kind: CellKind,
    /// The current value.
    pub value: RefCell<Value>,
    /// The metadata map, or nil; `reset-meta!` and `alter-meta!` replace it.
    pub meta: RefCell<Value>,
    /// The `(key, function)` watches, in the order they were added.
    pub watches: RefCell<Vec<(Value, Value)>>,
}

impl AtomCell {
    /// A new cell of `kind` holding `value` with metadata `meta` and no
    /// watches.
    pub fn new(kind: CellKind, value: Value, meta: Value) -> AtomCell {
        AtomCell {
            kind,
            value: RefCell::new(value),
            meta: RefCell::new(meta),
            watches: RefCell::new(Vec::new()),
        }
    }
}

/// A delay or a future, `clojure.lang.Delay` and a `future-call` future on
/// the JVM (#1237). A delay runs its thunk at the first `deref`/`force` and
/// keeps the value; the bootstrap runs a future's body in the calling
/// thread when it is created, so a future is always realized. A future
/// whose body threw keeps a thunk that throws again at every `deref`
/// (#1363).
pub struct DelayCell {
    /// Whether the cell is a future rather than a delay.
    pub future: bool,
    /// The function a delay has not called yet; `None` once realized.
    pub thunk: RefCell<Option<Value>>,
    /// The value, once realized.
    pub value: RefCell<Option<Value>>,
}

impl DelayCell {
    /// An unrealized delay that calls `thunk`.
    pub fn delay(thunk: Value) -> DelayCell {
        DelayCell {
            future: false,
            thunk: RefCell::new(Some(thunk)),
            value: RefCell::new(None),
        }
    }

    /// A realized future holding `value`.
    pub fn future(value: Value) -> DelayCell {
        DelayCell {
            future: true,
            thunk: RefCell::new(None),
            value: RefCell::new(Some(value)),
        }
    }

    /// A future whose body threw: `thunk` throws its failure at every
    /// `deref`, as `deref` of a failed JVM future throws.
    pub fn failed_future(thunk: Value) -> DelayCell {
        DelayCell {
            future: true,
            thunk: RefCell::new(Some(thunk)),
            value: RefCell::new(None),
        }
    }

    /// Whether the value is computed, as `realized?` tests: a future, which
    /// has run, always is.
    pub fn is_realized(&self) -> bool {
        self.future || self.value.borrow().is_some()
    }
}

#[cfg(test)]
#[path = "../tests/unit/var/mod.rs"]
mod tests;
