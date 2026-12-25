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
use clojure_value::{pr_str, print_str, utf16, NativeFn, Scope, Value, Var, Writer};
use std::cell::RefCell;
use std::rc::Rc;

#[path = "output/print_methods.rs"]
mod print_methods;

/// The namespace of the stream Vars.
const CORE_NS: &str = "clojure.core";

/// `text` as the JVM's UTF-8 output encodes it: the two halves of a pair
/// written apart form their character, and a lone surrogate half is `?`
/// (#1283).
pub(crate) fn encoded(text: String) -> String {
    match utf16::joined(&text) {
        std::borrow::Cow::Borrowed(_) => text,
        std::borrow::Cow::Owned(joined) => utf16::printable(&joined).into_owned(),
    }
}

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
        self.write_to(writer, text);
    }

    /// Appends `text` to `writer`.
    fn write_to(&self, writer: &Writer, text: &str) {
        match writer {
            Writer::Stdout => self.stdout.borrow_mut().push_str(text),
            Writer::Stderr => self.stderr.borrow_mut().push_str(text),
            Writer::Buffer(buffer) => buffer.borrow_mut().push_str(text),
        }
    }
}

/// Installs the compiled core's writer primitives (#1315): `writer?`,
/// `write-to`, which appends a string to a writer, `byte-output?`,
/// `byte-input?`, `writable-channel?` and `readable-channel?`, false of every
/// interpreter value (#1357, #1363),
/// `flush-writer`, which has nothing to flush, and `writer->string`, the text
/// of a string writer.
fn install_writer_primitives(it: &mut Interp, sink: &Sink) {
    let is_writer = |args: &[Value]| Ok(Value::Bool(matches!(args, [Value::Writer(_)])));
    it.define(
        "writer?",
        Value::Native(NativeFn::new("writer?", is_writer)),
    );
    let target = sink.clone();
    let write_to = move |args: &[Value]| match args {
        [Value::Writer(writer), Value::Str(text)] => {
            target.write_to(writer, text);
            Ok(Value::Nil)
        }
        _ => Err("write-to requer um writer e uma string".to_string()),
    };
    it.define(
        "write-to",
        Value::Native(NativeFn::new("write-to", write_to)),
    );
    // The interpreter has no byte streams or channels yet (#1363), so
    // `.write` of the compiled core reaches its writer branch (#1357).
    for predicate in [
        "byte-output?",
        "byte-input?",
        "writable-channel?",
        "readable-channel?",
    ] {
        let none = |_: &[Value]| Ok(Value::Bool(false));
        it.define(predicate, Value::Native(NativeFn::new(predicate, none)));
    }
    let flush = |_: &[Value]| Ok(Value::Nil);
    it.define(
        "flush-writer",
        Value::Native(NativeFn::new("flush-writer", flush)),
    );
    let text_of = |args: &[Value]| match args {
        [Value::Writer(writer)] => writer
            .text()
            .map(Value::str)
            .ok_or_else(|| "writer->string requer um string writer".to_string()),
        _ => Err("writer->string requer um writer".to_string()),
    };
    it.define(
        "writer->string",
        Value::Native(NativeFn::new("writer->string", text_of)),
    );
}

/// The text of `args`, each printed by `print` and separated by spaces.
fn joined(args: &[Value], print: fn(&Value) -> String) -> String {
    args.iter().map(print).collect::<Vec<_>>().join(" ")
}

/// Installs the stream Vars, the printing natives, `flush` and
/// `cljn.io/string-writer`, also as the compiled core's `string-writer`
/// primitive, whose optional non-negative capacity hint is ignored, as in
/// `cljn.io`.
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
    install_writer_primitives(it, &sink);
    let flush = |_: &[Value]| Ok(Value::Nil);
    it.define("flush", Value::Native(NativeFn::new("flush", flush)));
    let string_writer = |args: &[Value]| match args {
        [] | [Value::Int(0..)] => Ok(Value::Writer(Rc::new(Writer::Buffer(RefCell::default())))),
        _ => Err("string-writer aceita só uma capacidade não negativa".to_string()),
    };
    let native = NativeFn::new("cljn.io/string-writer", string_writer);
    it.define("cljn.io/string-writer", Value::Native(native.clone()));
    // The compiled core's `string-writer` primitive, as `StringWriter.` calls
    // it (#1315).
    it.define("string-writer", Value::Native(native));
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
