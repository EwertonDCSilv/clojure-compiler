//! The printed texts of interpreter values: `pr`, `print` and `str`.
//!
//! [`pr_str`] and [`print_str`] give the texts of the reader-readable and
//! plain printers, [`str_text`] the `toString` text `str` uses. Their
//! `_with` variants take a [`PrintHook`], which prints a value its own way,
//! as a program's `print-method` does on the JVM (#1357): the printer offers
//! it every value it reaches, the top-level one and each element, key and
//! item of a collection, and prints natively the values it declines.
//!
//! A lazy seq or a cons cell prints its realized items; a part not realized
//! prints as `(...)`, since the printer cannot run it.

use crate::{host, lazy, number_text, CellKind, DelayCell, List, Value, Writer};
use std::fmt::Write as _;

/// A program's own printer: the text of a value, or `None` to print it
/// natively.
pub type PrintHook<'h> = dyn FnMut(&Value) -> Option<String> + 'h;

/// Returns deterministic, readable `pr-str`-style text.
///
/// Strings and characters include delimiters or names and escape control
/// characters.
pub fn pr_str(v: &Value) -> String {
    Printer::text(v, true, None)
}

/// Returns deterministic `print`/`str`-style text.
///
/// Strings and characters are emitted without reader delimiters.
pub fn print_str(v: &Value) -> String {
    Printer::text(v, false, None)
}

/// The [`pr_str`] text of `v`, each value it reaches offered to `hook`.
pub fn pr_str_with(v: &Value, hook: &mut PrintHook<'_>) -> String {
    Printer::text(v, true, Some(hook))
}

/// The [`print_str`] text of `v`, each value it reaches offered to `hook`.
pub fn print_str_with(v: &Value, hook: &mut PrintHook<'_>) -> String {
    Printer::text(v, false, Some(hook))
}

/// Returns the `str` text of `v`, its `toString` on the JVM: a collection or
/// seq prints its items as `pr-str` does (#1291), a host object gives its own
/// text (#1280), and any other value its [`print_str`] text.
/// A record keeps its [`print_str`] text.
pub fn str_text(v: &Value) -> String {
    str_text_hooked(v, None)
}

/// The [`str_text`] of `v`: `v` itself prints by its `toString`, while the
/// elements of a collection or seq are offered to `hook`, as the JVM's
/// collection `toString` calls `print-method` on them.
pub fn str_text_with(v: &Value, hook: &mut PrintHook<'_>) -> String {
    str_text_hooked(v, Some(hook))
}

/// The [`str_text`] of `v`, the elements of a collection offered to `hook`.
fn str_text_hooked(v: &Value, hook: Option<&mut PrintHook<'_>>) -> String {
    let record = matches!(v, Value::Meta(annotated) if annotated.record.is_some());
    let collection = match v.unmeta() {
        Value::Host(object) => return host::host_str(object),
        Value::List(_) | Value::Vector(_) | Value::Map(_) | Value::Set(_) => !record,
        Value::LazySeq(_) | Value::Cons(_) => true,
        _ => false,
    };
    if !collection {
        return print_str(v);
    }
    let mut out = String::new();
    Printer {
        readable: true,
        hook,
    }
    .write_native(&mut out, v);
    out
}

/// Appends the printed form of `v`; `readable` selects `pr` quoting of
/// strings and characters. No hook applies.
pub(crate) fn write_value(out: &mut String, v: &Value, readable: bool) {
    Printer {
        readable,
        hook: None,
    }
    .write(out, v);
}

/// A printing pass: whether strings and characters print readably, and the
/// hook offered each value.
struct Printer<'p, 'h> {
    /// `pr` quoting of strings and characters.
    readable: bool,
    /// The program's printer, if any.
    hook: Option<&'p mut PrintHook<'h>>,
}

impl Printer<'_, '_> {
    /// The text of `v`, printed as `readable` selects and offered to `hook`.
    fn text(v: &Value, readable: bool, hook: Option<&mut PrintHook<'_>>) -> String {
        let mut out = String::new();
        Printer { readable, hook }.write(&mut out, v);
        out
    }

    /// Appends `v`: the hook's text for it, else its native form.
    fn write(&mut self, out: &mut String, v: &Value) {
        if let Some(hook) = self.hook.as_mut() {
            if let Some(text) = hook(v) {
                out.push_str(&text);
                return;
            }
        }
        self.write_native(out, v);
    }

    /// Appends the native form of `v`, its elements written by [`Self::write`].
    /// A double prints with the JVM's `Double.toString` digits, and NaN and
    /// the infinities as `##NaN`, `##Inf` and `##-Inf` (#619).
    fn write_native(&mut self, out: &mut String, v: &Value) {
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
            Value::Char(c) => self.write_char(out, *c),
            Value::Str(s) => self.write_str(out, s),
            Value::Regex(pattern) => {
                let _ = write!(out, "#\"{pattern}\"");
            }
            Value::Symbol(n) => {
                let _ = write!(out, "{n}");
            }
            Value::Keyword(n) => {
                let _ = write!(out, ":{n}");
            }
            Value::List(l) => self.write_items(out, ("(", ")"), l.iter()),
            Value::Vector(v) => self.write_items(out, ("[", "]"), v.iter()),
            Value::Set(v) => self.write_items(out, ("#{", "}"), v.iter()),
            Value::Map(pairs) => self.write_map(out, pairs.iter()),
            Value::Meta(annotated) => {
                if let Some(record) = &annotated.record {
                    let _ = write!(out, "#{}", record.class);
                }
                // The hook saw the annotated value; its content prints natively.
                self.write_native(out, &annotated.value)
            }
            Value::LazySeq(_) | Value::Cons(_) => match lazy::realized_items(v) {
                Some(items) => self.write_native(out, &Value::List(List::from_vec(items))),
                None => out.push_str("(...)"),
            },
            other => self.write_reference(out, other),
        }
    }

    /// Appends a character: its reader name when readable, else itself.
    fn write_char(&self, out: &mut String, c: char) {
        if self.readable {
            let _ = write!(out, "\\{}", char_name(c));
        } else {
            out.push(c);
        }
    }

    /// Appends a string: quoted and escaped when readable, else itself.
    fn write_str(&self, out: &mut String, s: &str) {
        if !self.readable {
            out.push_str(s);
            return;
        }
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
    }

    /// Appends `items` between the `(open, close)` delimiters, separated by
    /// spaces.
    fn write_items<'v>(
        &mut self,
        out: &mut String,
        (open, close): (&str, &str),
        items: impl Iterator<Item = &'v Value>,
    ) {
        out.push_str(open);
        for (i, item) in items.enumerate() {
            if i > 0 {
                out.push(' ');
            }
            self.write(out, item);
        }
        out.push_str(close);
    }

    /// Appends the entries of a map as `{k v, k v}`.
    fn write_map<'v>(
        &mut self,
        out: &mut String,
        pairs: impl Iterator<Item = (&'v Value, &'v Value)>,
    ) {
        out.push('{');
        for (i, (k, val)) in pairs.enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            self.write(out, k);
            out.push(' ');
            self.write(out, val);
        }
        out.push('}');
    }

    /// Appends a function, reference, exception, Var, namespace, writer or
    /// host object.
    fn write_reference(&mut self, out: &mut String, v: &Value) {
        match v {
            Value::Fn(c) => {
                let _ = write!(out, "#<fn {}>", c.name.as_deref().unwrap_or("anonymous"));
            }
            Value::Native(n) => {
                let _ = write!(out, "#<native {}>", n.name);
            }
            Value::Atom(cell) => {
                let volatile = cell.kind == CellKind::Volatile;
                out.push_str(if volatile { "#<volatile " } else { "#<atom " });
                self.write(out, &cell.value.borrow());
                out.push('>');
            }
            Value::Exception(thrown) if self.readable => {
                out.push_str("#error ");
                write_value(out, &Value::str(thrown.describe().as_str()), true);
            }
            Value::Exception(thrown) => out.push_str(&thrown.describe()),
            Value::Var(var) if var.is_anonymous() => out.push_str("#<Var: --unnamed-->"),
            Value::Var(var) => {
                let _ = write!(out, "#'{}", var.qualified_name());
            }
            Value::Namespace(namespace) if self.readable => {
                let _ = write!(
                    out,
                    "#object[clojure.lang.Namespace \"{}\"]",
                    namespace.name
                );
            }
            Value::Namespace(namespace) => out.push_str(&namespace.name),
            Value::Writer(writer) => write_writer(out, writer, self.readable),
            Value::Host(object) => host::write_host(out, object, self.readable),
            Value::Delay(cell) => self.write_delay(out, cell),
            // INVARIANT: `write_native` writes every other variant itself.
            _ => {}
        }
    }

    /// Writes a delay or future as `#<delay value>`, `#<delay :pending>`
    /// before a delay is realized, or `#<future :failed>` for a future
    /// whose body threw.
    fn write_delay(&mut self, out: &mut String, cell: &DelayCell) {
        out.push_str(if cell.future { "#<future " } else { "#<delay " });
        match &*cell.value.borrow() {
            Some(value) => self.write(out, value),
            None if cell.future => out.push_str(":failed"),
            None => out.push_str(":pending"),
        }
        out.push('>');
    }
}

/// Writes `writer` as `pr` (`readable`) or `str` prints it: a string
/// writer's `str` is its text, as `StringWriter.toString` on the JVM, a byte
/// output stream's is its bytes decoded as UTF-8, as
/// `ByteArrayOutputStream.toString`, and any other form is `#object[class]`.
fn write_writer(out: &mut String, writer: &Writer, readable: bool) {
    match writer {
        Writer::Buffer(text) if !readable => out.push_str(&text.borrow()),
        Writer::Bytes(bytes) if !readable => {
            out.push_str(&String::from_utf8_lossy(&bytes.borrow()))
        }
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

#[cfg(test)]
#[path = "../tests/unit/print/mod.rs"]
mod tests;
