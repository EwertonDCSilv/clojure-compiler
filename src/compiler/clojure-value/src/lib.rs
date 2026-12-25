//! Values owned by the bootstrap interpreter.
//!
//! [`Value`] is a safe Rust representation used only while interpreting source
//! during bootstrap. It is not the tagged 64-bit `Value` ABI used by generated
//! native code and the C runtime. Sharing uses [`Rc`]; opaque regex literals retain
//! the syntax layer's [`Arc`] identity without an engine. Lists are immutable cons
//! cells; vectors ([`PVec`]), maps ([`PMap`]) and sets ([`PSet`]) are the
//! persistent tries of the JVM and the C runtime, hashed with [`hasheq`], so
//! they iterate in the compiled program's order (#1279). The C runtime's own
//! values and its garbage collection belong to `clojure-codegen`.

use clojure_syntax::Name;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

/// Backwards-compatible exported name for syntax-level names.
pub use clojure_syntax::Name as SymName;

mod closure;
mod exception;
mod hamt;
mod hash;
mod host;
mod instant_text;
mod lazy;
mod meta;
mod number_text;
mod pmap;
mod pvec;
mod record;
pub mod utf16;
mod var;
mod writer;
pub use closure::{Closure, FnMethod};
pub use exception::Thrown;
pub use hash::{hasheq, identity_hash, in_hash_order, mix_coll_hash};
pub use host::HostObject;
pub use lazy::{cons_cell, realized_items, ConsCell, LazySeq};
pub use meta::{unmeta_all, Annotated};
pub use number_text::double_str_text;
pub use pmap::{MapIter, PMap, PSet, ARRAY_MAP_MAX};
pub use pvec::PVec;
pub use record::RecordType;
pub use var::{AtomCell, CellKind, DelayCell, Namespace, Var};
pub use writer::Writer;

/// Runtime value understood by the bootstrap interpreter.
#[derive(Clone)]
pub enum Value {
    /// The singleton `nil` value.
    Nil,
    /// A boolean value.
    Bool(bool),
    /// A signed 64-bit integer.
    Int(i64),
    /// A `clojure.lang.BigInt`, limited to the 128-bit range (#995).
    ///
    /// Arithmetic that involves a BigInt yields a BigInt, as on the JVM, so a
    /// macro can compute with literals such as `18446744073709551616N`.
    BigInt(i128),
    /// An IEEE-754 double-precision number.
    Float(f64),
    /// A Unicode scalar value.
    Char(char),
    /// An immutable UTF-8 string.
    Str(Rc<str>),
    /// Opaque regex text shared with its source literal; matching is not implemented.
    ///
    /// Equality uses allocation identity. Cloning/evaluating the same literal
    /// preserves identity; separately read literals remain distinct.
    Regex(Arc<str>),
    /// A symbolic name treated as data.
    Symbol(Rc<Name>),
    /// An internable keyword name, stored directly during bootstrap.
    Keyword(Rc<Name>),
    /// An immutable singly linked list.
    List(Rc<List>),
    /// A persistent vector (#1279).
    Vector(PVec),
    /// A persistent array or hash map, in the JVM's iteration order (#1279).
    Map(PMap),
    /// A persistent hash set, in the JVM's iteration order (#1279).
    Set(PSet),
    /// An interpreted closure with one or more arities.
    Fn(Rc<Closure>),
    /// A primitive implemented in Rust.
    Native(Rc<NativeFn>),
    /// A symbol or collection carrying metadata (ADR-0028 G14, #994).
    Meta(Rc<Annotated>),
    /// A mutable reference cell created by `atom`, equal only to itself (#994).
    Atom(Rc<AtomCell>),
    /// An exception built by a constructor or `ex-info`, equal only to itself (#921).
    Exception(Rc<Thrown>),
    /// A first-class Var, equal only to itself (#1194).
    Var(Rc<Var>),
    /// An output target, equal only to itself (#1195).
    Writer(Rc<Writer>),
    /// A delay or future, equal only to itself (#1237).
    Delay(Rc<DelayCell>),
    /// A namespace object, equal only to itself (#1194).
    Namespace(Rc<Namespace>),
    /// A lazy seq, realized by the interpreter (#1198).
    LazySeq(Rc<LazySeq>),
    /// An item followed by any seqable tail (#1198).
    Cons(Rc<ConsCell>),
    /// A host object of the compiled core, equal only to itself (#1199).
    Host(Rc<HostObject>),
}

/// Persistent list built from immutable cons cells.
pub enum List {
    /// Empty list.
    Empty,
    /// One head value followed by a shared tail.
    Cons {
        /// First value in this cell.
        head: Value,
        /// Remaining immutable list.
        tail: Rc<List>,
        /// Cached number of cells from this node onward.
        count: usize,
    },
}

impl List {
    /// Creates an empty shared list.
    pub fn empty() -> Rc<List> {
        Rc::new(List::Empty)
    }

    /// Returns the cached number of elements in `O(1)`.
    pub fn count(&self) -> usize {
        match self {
            List::Empty => 0,
            List::Cons { count, .. } => *count,
        }
    }

    /// Prepends `head` to `tail` without modifying the tail.
    pub fn cons(head: Value, tail: Rc<List>) -> Rc<List> {
        let count = tail.count() + 1;
        Rc::new(List::Cons { head, tail, count })
    }

    /// Converts a vector to a list while preserving iteration order.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_value::{List, Value};
    ///
    /// let list = List::from_vec(vec![Value::Int(1), Value::Int(2)]);
    /// assert_eq!(list.iter().cloned().collect::<Vec<_>>(), vec![
    ///     Value::Int(1),
    ///     Value::Int(2),
    /// ]);
    /// ```
    pub fn from_vec(items: Vec<Value>) -> Rc<List> {
        let mut acc = List::empty();
        for v in items.into_iter().rev() {
            acc = List::cons(v, acc);
        }
        acc
    }

    /// Iterates from the list head to its empty tail.
    pub fn iter(&self) -> ListIter<'_> {
        ListIter { cur: self }
    }
}

/// Borrowing iterator over an immutable [`List`].
pub struct ListIter<'a> {
    cur: &'a List,
}

impl<'a> Iterator for ListIter<'a> {
    type Item = &'a Value;
    fn next(&mut self) -> Option<&'a Value> {
        match self.cur {
            List::Empty => None,
            List::Cons { head, tail, .. } => {
                self.cur = tail;
                Some(head)
            }
        }
    }
}

/// Callable signature used by Rust bootstrap primitives.
///
/// Primitive failures use user-facing strings; `clojure-interp` attaches the
/// call-site span at the interpreter boundary.
pub type NativeCallable = dyn Fn(&[Value]) -> Result<Value, String>;

/// Named primitive implemented in Rust.
pub struct NativeFn {
    /// Name used in printed values and error context.
    pub name: String,
    /// Primitive implementation.
    pub f: Box<NativeCallable>,
    /// Whether the primitive receives its arguments with their metadata; the
    /// interpreter strips it otherwise (#994).
    pub keeps_meta: bool,
}

impl NativeFn {
    /// Wraps a Rust closure as a shared bootstrap primitive.
    pub fn new(
        name: impl Into<String>,
        f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
    ) -> Rc<NativeFn> {
        Rc::new(NativeFn {
            name: name.into(),
            f: Box::new(f),
            keeps_meta: false,
        })
    }

    /// Wraps a Rust closure that reads or keeps the metadata of its arguments.
    pub fn keeping_meta(
        name: impl Into<String>,
        f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
    ) -> Rc<NativeFn> {
        Rc::new(NativeFn {
            name: name.into(),
            f: Box::new(f),
            keeps_meta: true,
        })
    }
}

/// Immutable lexical frame linked to an optional parent frame.
///
/// Bindings are searched from the end so a later binding shadows an earlier
/// binding in the same frame before lookup continues in the parent.
pub struct Scope {
    bindings: Vec<(String, Value)>,
    parent: Option<Rc<Scope>>,
}

impl Scope {
    /// Creates a lexical frame with an optional parent.
    pub fn child(parent: Option<Rc<Scope>>, bindings: Vec<(String, Value)>) -> Rc<Scope> {
        Rc::new(Scope { bindings, parent })
    }

    /// Finds and clones the nearest value bound to `name`.
    pub fn lookup(&self, name: &str) -> Option<Value> {
        if let Some((_, v)) = self.bindings.iter().rev().find(|(n, _)| n == name) {
            return Some(v.clone());
        }
        self.parent.as_ref().and_then(|p| p.lookup(name))
    }

    /// Every distinct name visible from this frame, innermost first: the
    /// locals a macro's `&env` maps (#1234).
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        let mut frame = Some(self);
        while let Some(scope) = frame {
            for (name, _) in scope.bindings.iter().rev() {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            frame = scope.parent.as_deref();
        }
        names
    }
}

impl Value {
    /// Creates an immutable string value.
    pub fn str(s: impl Into<Rc<str>>) -> Value {
        Value::Str(s.into())
    }

    /// Creates a symbol value from a syntax name.
    pub fn symbol(name: Name) -> Value {
        Value::Symbol(Rc::new(name))
    }

    /// Creates a keyword value from a syntax name.
    pub fn keyword(name: Name) -> Value {
        Value::Keyword(Rc::new(name))
    }

    /// Returns Clojure truthiness: only `nil` and `false` are false.
    pub fn is_truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    /// Returns the bootstrap category name used in diagnostics.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) => "integer",
            Value::BigInt(_) => "bigint",
            Value::Float(_) => "float",
            Value::Char(_) => "char",
            Value::Str(_) => "string",
            Value::Regex(_) => "regex",
            Value::Symbol(_) => "symbol",
            Value::Keyword(_) => "keyword",
            Value::List(_) => "list",
            Value::Vector(_) => "vector",
            Value::Map(_) => "map",
            Value::Set(_) => "set",
            Value::Fn(_) => "function",
            Value::Native(_) => "function",
            Value::Meta(annotated) => annotated.value.type_name(),
            Value::Atom(_) => "atom",
            Value::Exception(_) => "exception",
            Value::Var(_) => "var",
            Value::Namespace(_) => "namespace",
            Value::Writer(_) => "writer",
            Value::Delay(_) => "delay",
            Value::LazySeq(_) => "lazy-seq",
            Value::Cons(_) => "cons",
            Value::Host(_) => "host-object",
        }
    }

    /// Returns whether the interpreter can invoke this value.
    ///
    /// Interpreted functions, native primitives, and keywords are callable.
    pub fn is_callable(&self) -> bool {
        matches!(self, Value::Fn(_) | Value::Native(_) | Value::Keyword(_))
    }
}

/// Implements bootstrap structural equality.
///
/// `nil` and `false` remain distinct, integers and floats do not widen
/// (`1 != 1.0`) while a long equals the BigInt of the same value (`5 = 5N`),
/// lists and vectors compare sequentially, and map or set iteration order is
/// ignored. Opaque regex values compare by shared literal
/// identity, preserving the distinction between separately read patterns.
/// Metadata is ignored, a record equals only a record of its class, and functions, atoms, exceptions, Vars, host
/// objects and namespaces compare by identity, as on the JVM. A lazy seq or a cons cell
/// compares its realized items sequentially; an unrealized lazy seq equals
/// only itself, as this crate cannot realize it.
impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        use Value::*;
        // A record equals only a record of its type (#1267).
        let class = |value: &Value| value.record_type().map(|record| record.class.clone());
        if class(self) != class(other) {
            return false;
        }
        match (self.unmeta(), other.unmeta()) {
            (Nil, Nil) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (BigInt(a), BigInt(b)) => a == b,
            (Int(a), BigInt(b)) | (BigInt(b), Int(a)) => i128::from(*a) == *b,
            (Float(a), Float(b)) => a == b,
            (Char(a), Char(b)) => a == b,
            (Str(a), Str(b)) => a == b,
            (Regex(a), Regex(b)) => Arc::ptr_eq(a, b),
            (Symbol(a), Symbol(b)) => a == b,
            (Keyword(a), Keyword(b)) => a == b,
            (List(a), List(b)) => a.iter().eq(b.iter()),
            (Vector(a), Vector(b)) => a == b,
            (Set(a), Set(b)) => a.len() == b.len() && a.iter().all(|x| b.contains(x)),
            (Map(a), Map(b)) => {
                a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| v == w))
            }
            // Lists and vectors share sequential equality in the bootstrap.
            (List(a), Vector(b)) => a.iter().eq(b.iter()),
            (Vector(a), List(b)) => a.iter().eq(b.iter()),
            (Fn(a), Fn(b)) => Rc::ptr_eq(a, b),
            (Native(a), Native(b)) => Rc::ptr_eq(a, b),
            (Atom(a), Atom(b)) => Rc::ptr_eq(a, b),
            (Exception(a), Exception(b)) => Rc::ptr_eq(a, b),
            (Var(a), Var(b)) => Rc::ptr_eq(a, b),
            (Namespace(a), Namespace(b)) => Rc::ptr_eq(a, b),
            (Writer(a), Writer(b)) => Rc::ptr_eq(a, b),
            (Host(a), b) | (b, Host(a)) => host::host_equals(a, b),
            (Delay(a), Delay(b)) => Rc::ptr_eq(a, b),
            (a @ (LazySeq(_) | Cons(_)), b) | (a, b @ (LazySeq(_) | Cons(_))) => {
                lazy::lazy_eq(a, b)
            }
            _ => false,
        }
    }
}

/// Returns deterministic, readable `pr-str`-style text.
///
/// Strings and characters include delimiters or names and escape control
/// characters.
pub fn pr_str(v: &Value) -> String {
    let mut s = String::new();
    write_value(&mut s, v, true);
    s
}

/// Returns deterministic `print`/`str`-style text.
///
/// Strings and characters are emitted without reader delimiters.
pub fn print_str(v: &Value) -> String {
    let mut s = String::new();
    write_value(&mut s, v, false);
    s
}

/// Returns the `str` text of `v`, its `toString` on the JVM: a collection or
/// seq prints its items as `pr-str` does (#1291), a host object gives its own
/// text (#1280), and any other value its [`print_str`] text.
/// A record keeps its [`print_str`] text.
pub fn str_text(v: &Value) -> String {
    let record = matches!(v, Value::Meta(annotated) if annotated.record.is_some());
    match v.unmeta() {
        Value::Host(object) => host::host_str(object),
        Value::List(_) | Value::Vector(_) | Value::Map(_) | Value::Set(_) if !record => pr_str(v),
        Value::LazySeq(_) | Value::Cons(_) => pr_str(v),
        _ => print_str(v),
    }
}

/// Appends the printed form of `v`; `readable` selects `pr` quoting of strings and
/// characters. A double prints with the JVM's `Double.toString` digits, and
/// NaN and the infinities as `##NaN`, `##Inf` and `##-Inf` (#619).
fn write_value(out: &mut String, v: &Value, readable: bool) {
    use std::fmt::Write as _;
    match v {
        Value::Nil => out.push_str("nil"),
        Value::Bool(b) => {
            let _ = write!(out, "{b}");
        }
        Value::Int(n) => {
            let _ = write!(out, "{n}");
        }
        Value::BigInt(n) => {
            let _ = write!(out, "{n}N");
        }
        Value::Float(x) => number_text::write_double(out, *x),
        Value::Char(c) => {
            if readable {
                let _ = write!(out, "\\{}", char_name(*c));
            } else {
                out.push(*c);
            }
        }
        Value::Str(s) => {
            if readable {
                out.push('"');
                for c in s.chars() {
                    match c {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\t' => out.push_str("\\t"),
                        '\r' => out.push_str("\\r"),
                        c => out.push(c),
                    }
                }
                out.push('"');
            } else {
                out.push_str(s);
            }
        }
        Value::Regex(pattern) => {
            let _ = write!(out, "#\"{pattern}\"");
        }
        Value::Symbol(n) => {
            let _ = write!(out, "{n}");
        }
        Value::Keyword(n) => {
            let _ = write!(out, ":{n}");
        }
        Value::List(l) => {
            out.push('(');
            for (i, it) in l.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_value(out, it, readable);
            }
            out.push(')');
        }
        Value::Vector(v) => {
            out.push('[');
            for (i, it) in v.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_value(out, it, readable);
            }
            out.push(']');
        }
        Value::Set(v) => {
            out.push_str("#{");
            for (i, it) in v.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_value(out, it, readable);
            }
            out.push('}');
        }
        Value::Map(pairs) => {
            out.push('{');
            for (i, (k, val)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, k, readable);
                out.push(' ');
                write_value(out, val, readable);
            }
            out.push('}');
        }
        Value::Fn(c) => {
            let _ = write!(out, "#<fn {}>", c.name.as_deref().unwrap_or("anonymous"));
        }
        Value::Native(n) => {
            let _ = write!(out, "#<native {}>", n.name);
        }
        Value::Meta(annotated) => {
            if let Some(record) = &annotated.record {
                let _ = write!(out, "#{}", record.class);
            }
            write_value(out, &annotated.value, readable)
        }
        Value::Atom(cell) if cell.kind == CellKind::Volatile => {
            out.push_str("#<volatile ");
            write_value(out, &cell.value.borrow(), readable);
            out.push('>');
        }
        Value::Atom(cell) => {
            out.push_str("#<atom ");
            write_value(out, &cell.value.borrow(), readable);
            out.push('>');
        }
        Value::Exception(thrown) if readable => {
            out.push_str("#error ");
            write_value(out, &Value::str(thrown.describe().as_str()), true);
        }
        Value::Exception(thrown) => out.push_str(&thrown.describe()),
        Value::Var(var) if var.is_anonymous() => out.push_str("#<Var: --unnamed-->"),
        Value::Var(var) => {
            let _ = write!(out, "#'{}", var.qualified_name());
        }
        Value::Namespace(namespace) if readable => {
            let _ = write!(
                out,
                "#object[clojure.lang.Namespace \"{}\"]",
                namespace.name
            );
        }
        Value::Namespace(namespace) => out.push_str(&namespace.name),
        Value::Writer(writer) => write_writer(out, writer, readable),
        Value::Host(object) => host::write_host(out, object, readable),
        Value::Delay(cell) => write_delay(out, cell, readable),
        Value::LazySeq(_) | Value::Cons(_) => lazy::write_lazy(out, v, readable),
    }
}

/// Writes a delay or future as `#<delay value>`, or `#<delay :pending>`
/// before a delay is realized.
fn write_delay(out: &mut String, cell: &DelayCell, readable: bool) {
    out.push_str(if cell.future { "#<future " } else { "#<delay " });
    match &*cell.value.borrow() {
        Some(value) => write_value(out, value, readable),
        None => out.push_str(":pending"),
    }
    out.push('>');
}

/// Writes `writer` as `pr` (`readable`) or `str` prints it: a string
/// writer's `str` is its text, as `StringWriter.toString` on the JVM, and any
/// other form is `#object[class]`.
fn write_writer(out: &mut String, writer: &Writer, readable: bool) {
    match writer {
        Writer::Buffer(text) if !readable => out.push_str(&text.borrow()),
        _ => {
            out.push_str("#object[");
            out.push_str(writer.class_name());
            out.push(']');
        }
    }
}

/// Reader name of a character for `pr`: newline, tab, space, return, or the
/// character itself.
fn char_name(c: char) -> String {
    match c {
        '\n' => "newline".into(),
        '\t' => "tab".into(),
        ' ' => "space".into(),
        '\r' => "return".into(),
        c => c.to_string(),
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&pr_str(self))
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
