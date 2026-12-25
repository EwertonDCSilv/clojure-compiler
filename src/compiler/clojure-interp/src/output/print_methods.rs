//! The program's `print-method` in the interpreter's printing (#1357).
//!
//! The printing natives print with the native printer of `clojure-value`,
//! which cannot call interpreted code. Once the program adds a
//! `print-method` method other than `:default` (`__print-methods-active` in
//! `core.clj`), [`Interp::print_with_methods`] prints instead, at the
//! interpreter's native call site: the printer offers each value it reaches
//! to `__print-method-text`, which runs the method for the value's class and
//! returns its text, or nil to print the value natively. `pr`, `prn`,
//! `print`, `println`, `pr-str` and `print-str` offer every value, the
//! arguments included; `str` keeps the `toString` text of each argument and
//! offers only the elements of a collection, as the JVM's collection
//! `toString` calls `print-method` on them. Without such a method, the
//! natives run unchanged.

use crate::expansion_state::call_native;
use crate::{Control, EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::Name;
use clojure_value::{pr_str_with, print_str_with, str_text_with, utf16, Value};

/// The global of the atom that `__add-method` sets.
const ACTIVE: &str = "clojure.core/__print-methods-active";
/// The core helper that runs a value's `print-method` method.
const METHOD_TEXT: &str = "__print-method-text";

/// How a printing native renders its arguments.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Render {
    /// `pr`: readable, separated by spaces.
    Readable,
    /// `print`: plain, separated by spaces.
    Plain,
    /// `str`: the `toString` texts, concatenated.
    ToString,
}

/// What a printing native does with its text.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sink {
    /// Writes it to `*out*`, followed by a newline when the flag is set.
    Out(bool),
    /// Returns it as a string.
    Text,
}

/// The rendering and sink of printing native `name`, or `None` for another.
fn plan(name: &str) -> Option<(Render, Sink)> {
    Some(match name {
        "pr" => (Render::Readable, Sink::Out(false)),
        "prn" => (Render::Readable, Sink::Out(true)),
        "print" => (Render::Plain, Sink::Out(false)),
        "println" => (Render::Plain, Sink::Out(true)),
        "pr-str" => (Render::Readable, Sink::Text),
        "print-str" => (Render::Plain, Sink::Text),
        "str" => (Render::ToString, Sink::Text),
        _ => return None,
    })
}

/// The `str` text of one argument: nothing for nil, a regex's pattern, a
/// double's `Double.toString` text, else its [`str_text_with`] text.
fn str_piece(v: &Value, hook: &mut clojure_value::PrintHook<'_>) -> String {
    match v {
        Value::Nil => String::new(),
        Value::Regex(pattern) => pattern.to_string(),
        Value::Float(x) => clojure_value::double_str_text(*x),
        _ => str_text_with(v, hook),
    }
}

impl Interp {
    /// The result of printing native `name` with `args` through the
    /// program's `print-method`, or `None` when `name` is no printing native
    /// or the program added no method.
    pub(crate) fn print_with_methods(
        &mut self,
        name: &str,
        args: &[Value],
        span: Option<Span>,
    ) -> Option<E> {
        let (render, sink) = plan(name)?;
        if !self.print_methods_active() {
            return None;
        }
        Some(self.print_hooked(render, sink, args, span))
    }

    /// Whether the program added a `print-method` method other than
    /// `:default`.
    fn print_methods_active(&self) -> bool {
        matches!(self.get_global(ACTIVE), Some(Value::Atom(cell)) if cell.value.borrow().is_truthy())
    }

    /// Renders `args` as `render` selects, each value offered to the
    /// program's methods, and delivers the text to `sink`.
    ///
    /// # Errors
    ///
    /// The first failure of a method, or of writing to `*out*`.
    fn print_hooked(
        &mut self,
        render: Render,
        sink: Sink,
        args: &[Value],
        span: Option<Span>,
    ) -> E {
        let mut failure = None;
        let mut hook = |v: &Value| match self.method_text(v, span) {
            Ok(text) => text,
            Err(error) => {
                failure.get_or_insert(error);
                None
            }
        };
        let pieces: Vec<String> = args
            .iter()
            .map(|arg| match render {
                Render::Readable => pr_str_with(arg, &mut hook),
                Render::Plain => print_str_with(arg, &mut hook),
                Render::ToString => str_piece(arg, &mut hook),
            })
            .collect();
        if let Some(error) = failure {
            return Err(error);
        }
        let separator = if render == Render::ToString { "" } else { " " };
        let text = pieces.join(separator);
        match sink {
            Sink::Text => Ok(Value::str(utf16::joined(&text))),
            Sink::Out(newline) => self.print_out(text, newline, span),
        }
    }

    /// The text of the program's `print-method` method for `v`, or `None`
    /// when only the `:default` method applies.
    ///
    /// # Errors
    ///
    /// The failure of the method.
    fn method_text(&mut self, v: &Value, span: Option<Span>) -> Result<Option<String>, Control> {
        let helper = Name::qualified(crate::namespace::CORE_NS, METHOD_TEXT);
        let missing = || EvalError {
            msg: format!("{METHOD_TEXT} indisponível"),
            span,
        };
        let function = self.global(&helper).cloned().ok_or_else(missing)?;
        match self.invoke(&function, vec![v.clone()], span)? {
            Value::Str(text) => Ok(Some(text.to_string())),
            _ => Ok(None),
        }
    }

    /// Writes `text`, and a newline when `newline`, to `*out*` through the
    /// `print` native.
    ///
    /// # Errors
    ///
    /// The failure of the `print` native.
    fn print_out(&mut self, mut text: String, newline: bool, span: Option<Span>) -> E {
        if newline {
            text.push('\n');
        }
        let Some(Value::Native(print)) = self.get_global("print").cloned() else {
            let msg = "print indisponível".to_string();
            return Err(EvalError { msg, span }.into());
        };
        call_native(&print, &[Value::str(text)]).map_err(|msg| EvalError { msg, span }.into())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/print_methods/mod.rs"]
mod tests;
