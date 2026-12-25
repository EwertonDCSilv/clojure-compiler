//! Source-level Clojure forms produced by the reader.
//!
//! [`Form`] is deliberately structural: lists are not calls and symbols are not
//! resolved until `clojure-analyzer` consumes them. Every node is wrapped in
//! [`SForm`] so reader byte ranges survive macro expansion and diagnostics.
//! Symbols and keywords use owned strings in this bootstrap representation;
//! this is separate from the tagged native runtime ABI.

use clojure_span::Spanned;
use std::fmt;
use std::sync::Arc;

mod big_number;
mod double_text;

pub use big_number::{big_number_form, BigNumber, BigNumberKind};
pub use double_text::java_double_text;

/// A source-level form paired with its UTF-8 byte range.
pub type SForm = Spanned<Form>;

/// Symbol or keyword name, optionally qualified as `namespace/name`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Name {
    /// Namespace before the slash, or `None` for an unqualified name.
    pub ns: Option<String>,
    /// Unqualified name component.
    pub name: String,
}

impl Name {
    /// Creates an unqualified name.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_syntax::Name;
    ///
    /// assert_eq!(Name::simple("map").to_string(), "map");
    /// ```
    pub fn simple(name: impl Into<String>) -> Self {
        Name {
            ns: None,
            name: name.into(),
        }
    }

    /// Creates a namespace-qualified name.
    ///
    /// The constructor does not validate slash placement; the reader owns token
    /// syntax validation.
    pub fn qualified(ns: impl Into<String>, name: impl Into<String>) -> Self {
        Name {
            ns: Some(ns.into()),
            name: name.into(),
        }
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.ns {
            Some(ns) => write!(f, "{}/{}", ns, self.name),
            None => write!(f, "{}", self.name),
        }
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Structural source form.
///
/// A [`Form::List`] is only data at this layer. Operator position, special forms,
/// lexical bindings, and calls are assigned meaning by `clojure-analyzer`.
#[derive(Clone, PartialEq)]
pub enum Form {
    /// The `nil` literal.
    Nil,
    /// A boolean literal.
    Bool(bool),
    /// A signed 64-bit integer literal.
    Int(i64),
    /// An IEEE-754 double-precision literal.
    Float(f64),
    /// A Unicode scalar-value character literal.
    Char(char),
    /// An owned UTF-8 string literal after escape decoding.
    Str(String),
    /// Opaque regex token interior, retaining backslashes and escaped quotes.
    ///
    /// The reader owns lexical framing; no engine validates or compiles the
    /// pattern. Clones share literal identity without making forms non-Send.
    Regex(Arc<str>),
    /// A symbol that may be namespace-qualified.
    Symbol(Name),
    /// A keyword that may be namespace-qualified.
    Keyword(Name),
    /// Parenthesized forms in source order.
    List(Vec<SForm>),
    /// Bracketed forms in source order.
    Vector(Vec<SForm>),
    /// Key/value pairs preserving reader order.
    Map(Vec<(SForm, SForm)>),
    /// Set elements preserving reader order at this stage.
    Set(Vec<SForm>),
    /// Reader metadata (`^meta form`) attached to another form.
    Meta {
        /// Metadata expression following `^`.
        meta: Box<SForm>,
        /// Form carrying the metadata.
        form: Box<SForm>,
    },
}

impl Form {
    /// Creates an unqualified symbol form.
    pub fn sym(name: &str) -> Form {
        Form::Symbol(Name::simple(name))
    }

    /// Creates an unqualified keyword form.
    pub fn kw(name: &str) -> Form {
        Form::Keyword(Name::simple(name))
    }

    /// Returns a stable human-readable category for diagnostics.
    pub fn kind(&self) -> &'static str {
        match self {
            Form::Nil => "nil",
            Form::Bool(_) => "boolean",
            Form::Int(_) => "integer",
            Form::Float(_) => "float",
            Form::Char(_) => "char",
            Form::Str(_) => "string",
            Form::Regex(_) => "regex",
            Form::Symbol(_) => "symbol",
            Form::Keyword(_) => "keyword",
            Form::List(_) => "list",
            Form::Vector(_) => "vector",
            Form::Map(_) => "map",
            Form::Set(_) => "set",
            Form::Meta { .. } => "meta",
        }
    }

    /// Recursively removes outer metadata wrappers.
    ///
    /// Non-metadata forms are returned unchanged by reference.
    pub fn strip_meta(&self) -> &Form {
        match self {
            Form::Meta { form, .. } => form.node.strip_meta(),
            other => other,
        }
    }
}

/// Produces deterministic `pr-str`-like text for dumps and golden tests.
impl fmt::Display for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Form::Nil => write!(f, "nil"),
            Form::Bool(b) => write!(f, "{b}"),
            Form::Int(n) => write!(f, "{n}"),
            Form::Float(x) => write_float(f, *x),
            Form::Char(c) => write!(f, "\\{}", char_name(*c)),
            Form::Str(s) => write!(f, "\"{}\"", escape_str(s)),
            Form::Regex(pattern) => write!(f, "#\"{pattern}\""),
            Form::Symbol(n) => write!(f, "{n}"),
            Form::Keyword(n) => write!(f, ":{n}"),
            Form::List(items) => match BigNumber::of(self) {
                Some(number) => write!(f, "{number}"),
                None => write_seq(f, "(", items, ")"),
            },
            Form::Vector(items) => write_seq(f, "[", items, "]"),
            Form::Set(items) => write_seq(f, "#{", items, "}"),
            Form::Map(pairs) => {
                write!(f, "{{")?;
                for (i, (k, v)) in pairs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{} {}", k.node, v.node)?;
                }
                write!(f, "}}")
            }
            Form::Meta { meta, form } => write_meta(f, &meta.node, &form.node),
        }
    }
}

impl fmt::Debug for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Writes `form` with its metadata as Clojure's `print-meta` does under
/// `*print-meta*`: nothing for an empty map, `^tag` for a map whose only key
/// is `:tag`, and `^{...}` for any other map. A descriptor that is not a map
/// (only built outside the reader) keeps its own text.
fn write_meta(f: &mut fmt::Formatter<'_>, meta: &Form, form: &Form) -> fmt::Result {
    match meta {
        Form::Map(pairs) if pairs.is_empty() => write!(f, "{form}"),
        Form::Map(pairs) => match pairs.as_slice() {
            [(key, tag)] if is_simple_keyword(&key.node, "tag") => {
                write!(f, "^{} {form}", tag.node)
            }
            _ => write!(f, "^{meta} {form}"),
        },
        _ => write!(f, "^{meta} {form}"),
    }
}

/// Whether `form` is the unqualified keyword `:name`.
fn is_simple_keyword(form: &Form, name: &str) -> bool {
    matches!(form, Form::Keyword(key) if key.ns.is_none() && key.name == name)
}

/// Writes `items` separated by spaces between `open` and `close`.
fn write_seq(f: &mut fmt::Formatter<'_>, open: &str, items: &[SForm], close: &str) -> fmt::Result {
    write!(f, "{open}")?;
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            write!(f, " ")?;
        }
        write!(f, "{}", it.node)?;
    }
    write!(f, "{close}")
}

/// Writes a float so that the reader reads the same value back.
///
/// Non-finite values use Clojure's symbolic `##Inf`, `##-Inf`, and `##NaN`;
/// finite values use the `Double.toString` text, which always keeps a fraction
/// digit, so dumps do not change the form category and match the JVM.
fn write_float(f: &mut fmt::Formatter<'_>, x: f64) -> fmt::Result {
    if x.is_nan() {
        write!(f, "##NaN")
    } else if x.is_infinite() {
        write!(f, "{}", if x > 0.0 { "##Inf" } else { "##-Inf" })
    } else {
        f.write_str(&double_text::java_double_text(x))
    }
}

/// Reader name of a character (`newline`, `tab`, `space`, `return`, `backspace`,
/// `formfeed`), or the character itself.
fn char_name(c: char) -> String {
    match c {
        '\n' => "newline".to_string(),
        '\t' => "tab".to_string(),
        ' ' => "space".to_string(),
        '\r' => "return".to_string(),
        '\u{8}' => "backspace".to_string(),
        '\u{c}' => "formfeed".to_string(),
        c => c.to_string(),
    }
}

/// Escapes the characters Clojure's string printer escapes (`char-escape-string`);
/// other control characters print as themselves, as on the JVM.
fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
