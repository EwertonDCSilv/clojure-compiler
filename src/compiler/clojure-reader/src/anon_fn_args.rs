//! Validates the argument placeholders and nesting of anonymous function
//! literals `#(...)`.
//!
//! As in Clojure 1.12.5 `LispReader.ArgReader`, inside `#(...)` every token
//! that starts with `%` must match `argPat`, `%(?:(&)|([1-9][0-9]*))?`: bare
//! `%` (the first argument), `%&` (the rest argument), or `%N` without a
//! leading zero. Any other such token (`%0`, `%01`, `%1.5`, `%foo`, `%&x`) is
//! E0038 over the token. `N` is limited to 20, the most positional parameters
//! a Clojure function accepts: the JVM reads `%21` and its compiler then
//! rejects the function, while the native reader rejects the token, which
//! also bounds the parameter vector it builds. Outside `#(...)`, `%`-tokens
//! are ordinary symbols.
//!
//! A `#(` read while another `#(...)` is open is E0037 over the inner `#(`,
//! also inside `#_`, as the JVM `FnReader` rejects it before reading its body.
//! A placeholder under syntax-quote still counts toward the arity and expands
//! to an auto-gensym named after the parameter, like the JVM parameter symbol.
//! A `#(...)` read inside a syntax-quote template names its parameters
//! `%N#` and `%&#`, so that template turns them into auto-gensyms (#961).

use crate::discard::DiscardedArgs;
use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;

/// The most positional parameters `%N` may name.
pub(crate) const MAX_POSITIONAL: u32 = 20;

/// One valid argument placeholder of an anonymous function literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placeholder {
    /// `%` or `%N`: the positional parameter with this 1-based index.
    Positional(u32),
    /// `%&`: the rest parameter.
    Rest,
}

impl Placeholder {
    /// The parameter name the reader binds: `%N` or `%&`.
    pub(crate) fn canonical_name(self) -> String {
        match self {
            Self::Positional(index) => format!("%{index}"),
            Self::Rest => "%&".to_string(),
        }
    }
}

impl DiscardedArgs {
    /// Counts `placeholder` toward the anonymous function's parameters.
    pub(crate) fn record(&mut self, placeholder: Placeholder) {
        match placeholder {
            Placeholder::Positional(index) => self.max_pos = self.max_pos.max(index),
            Placeholder::Rest => self.has_rest = true,
        }
    }
}

/// The placeholder spelled `token`, or `None` when `token` does not match
/// `argPat` or names a parameter past [`MAX_POSITIONAL`].
pub(crate) fn placeholder(token: &str) -> Option<Placeholder> {
    match token.strip_prefix('%')? {
        "" => Some(Placeholder::Positional(1)),
        "&" => Some(Placeholder::Rest),
        digits
            if digits.starts_with(|c: char| matches!(c, '1'..='9'))
                && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            let index = digits.parse::<u32>().ok()?;
            (index <= MAX_POSITIONAL).then_some(Placeholder::Positional(index))
        }
        _ => None,
    }
}

impl Reader<'_> {
    /// Whether an anonymous function literal is being read.
    pub(crate) fn in_anon_fn(&self) -> bool {
        self.discarded_args.is_some()
    }

    /// Builds E0038 for the `%`-token `token` at `span`, read inside `#(...)`.
    pub(crate) fn invalid_placeholder(&self, token: &str, span: Span) -> Diagnostic {
        self.err(
            "E0038",
            format!("placeholder inválido `{token}` em `#()`"),
            span,
        )
        .with_help(format!(
            "use `%`, `%&` ou `%N` com N de 1 a {MAX_POSITIONAL}, sem zero à esquerda"
        ))
    }

    /// Consumes the `(` of a nested `#(` that starts at `start` and builds
    /// E0037 over it.
    pub(crate) fn nested_anon_fn(&mut self, start: u32) -> Diagnostic {
        self.bump(); // Consume '('.
        self.err(
            "E0037",
            "`#()` aninhado não é permitido",
            self.span_from(start),
        )
        .with_help("use `(fn [...] ...)` para a função interna")
    }
}

#[cfg(test)]
#[path = "../tests/unit/anon_fn_args/mod.rs"]
mod tests;
