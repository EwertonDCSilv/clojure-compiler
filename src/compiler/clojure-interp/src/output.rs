//! Printing through `*out*` and `*err*` in the bootstrap interpreter (#1195).
//!
//! `print`, `println`, `pr`, `prn` and `newline` write to the [`Writer`]
//! that `*out*` holds now, so a `binding` of `*out*` redirects them as on
//! the JVM. `*out*`'s root is the captured standard output
//! ([`Interp::take_output`]) and `*err*`'s is the captured error text
//! ([`Interp::take_errors`]); a `cljn.io/string-writer` collects the text in
//! memory, and `str` of it gives that text. `with-out-str` binds `*out*` to
//! a fresh string writer for its body. `flush` has nothing to flush, since
//! the output is captured, and `*flush-on-newline*` is only bindable.

use crate::{Interp, E};
use clojure_span::Span;
use clojure_syntax::{Name, SForm};
use clojure_value::{pr_str, print_str, NativeFn, Scope, Value, Var, Writer};
use std::cell::RefCell;
use std::rc::Rc;

/// The namespace of the stream Vars.
const CORE_NS: &str = "clojure.core";

/// Where the printing natives write: the Writer `out` holds now.
#[derive(Clone)]
struct Sink {
    /// The Var `clojure.core/*out*`.
    out: Rc<Var>,
    /// The captured standard output.
    stdout: Rc<RefCell<String>>,
    /// The captured error text.
    stderr: Rc<RefCell<String>>,
}

impl Sink {
    /// Appends `text` to the Writer `*out*` holds; a value that is not a
    /// Writer writes to the standard output.
    fn write(&self, text: &str) {
        let target = self.out.value();
        let Some(Value::Writer(writer)) = target.as_ref().map(Value::unmeta) else {
            self.stdout.borrow_mut().push_str(text);
            return;
        };
        match &**writer {
            Writer::Stdout => self.stdout.borrow_mut().push_str(text),
            Writer::Stderr => self.stderr.borrow_mut().push_str(text),
            Writer::Buffer(buffer) => buffer.borrow_mut().push_str(text),
        }
    }
}

/// The text of `args`, each printed by `print` and separated by spaces.
fn joined(args: &[Value], print: fn(&Value) -> String) -> String {
    args.iter().map(print).collect::<Vec<_>>().join(" ")
}

/// Installs the stream Vars, the printing natives, `flush` and
/// `cljn.io/string-writer`, whose optional non-negative capacity hint is
/// ignored, as in `cljn.io`.
pub(crate) fn install(it: &mut Interp) {
    let out = stream_var(it, "*out*", Value::Writer(Rc::new(Writer::Stdout)));
    stream_var(it, "*err*", Value::Writer(Rc::new(Writer::Stderr)));
    stream_var(it, "*flush-on-newline*", Value::Bool(true));
    let sink = Sink {
        out,
        stdout: Rc::clone(&it.output),
        stderr: Rc::clone(&it.errors),
    };
    printer(it, &sink, "print", |args| joined(args, print_str));
    printer(it, &sink, "println", |args| joined(args, print_str) + "\n");
    printer(it, &sink, "pr", |args| joined(args, pr_str));
    printer(it, &sink, "prn", |args| joined(args, pr_str) + "\n");
    printer(it, &sink, "newline", |_| "\n".to_string());
    let flush = |_: &[Value]| Ok(Value::Nil);
    it.define("flush", Value::Native(NativeFn::new("flush", flush)));
    let string_writer = |args: &[Value]| match args {
        [] | [Value::Int(0..)] => Ok(Value::Writer(Rc::new(Writer::Buffer(RefCell::default())))),
        _ => Err("string-writer aceita só uma capacidade não negativa".to_string()),
    };
    let native = NativeFn::new("cljn.io/string-writer", string_writer);
    it.define("cljn.io/string-writer", Value::Native(native));
}

/// Defines the `^:dynamic` core Var `name` with root `root`, and returns it.
fn stream_var(it: &mut Interp, name: &str, root: Value) -> Rc<Var> {
    it.define(name, root.clone());
    let var = it.intern_var(CORE_NS, name);
    *var.root.borrow_mut() = Some(root);
    let dynamic = (Value::keyword(Name::simple("dynamic")), Value::Bool(true));
    let mut entries = match var.meta.borrow().unmeta() {
        Value::Map(entries) => entries.to_vec(),
        _ => Vec::new(),
    };
    entries.push(dynamic);
    *var.meta.borrow_mut() = Value::Map(clojure_value::PMap::from_pairs(entries));
    var
}

/// Defines the native `name`, which writes the text `render` makes of its
/// arguments to `sink` and returns nil. It sees their metadata, so a
/// record prints as one (#1267).
fn printer(it: &mut Interp, sink: &Sink, name: &'static str, render: fn(&[Value]) -> String) {
    let sink = sink.clone();
    let native = NativeFn::keeping_meta(name, move |args: &[Value]| {
        sink.write(&render(args));
        Ok(Value::Nil)
    });
    it.define(name, Value::Native(native));
}

impl Interp {
    /// `(with-out-str body...)`: the text the body prints, as a string. The
    /// body runs with `*out*` bound to a fresh string writer, so its output
    /// is kept out of the program's output and is discarded when the body
    /// fails, as on the JVM.
    pub(crate) fn sf_with_out_str(
        &mut self,
        body: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> E {
        let buffer = Rc::new(Writer::Buffer(RefCell::default()));
        let out = self.intern_var(CORE_NS, "*out*");
        let pairs = vec![(out, Value::Writer(Rc::clone(&buffer)))];
        self.within_frame(pairs, span, |it| it.sf_do(body, env))?;
        Ok(buffer.text().map_or(Value::Nil, Value::str))
    }
}

#[cfg(test)]
#[path = "../tests/unit/output/mod.rs"]
mod tests;
