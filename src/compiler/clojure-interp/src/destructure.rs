//! Vector and map destructuring for the bootstrap interpreter (issue #245).
//!
//! `let*` binds patterns through [`Interp::bind_pattern`] while evaluating, and
//! `fn` rewrites each pattern parameter into a generated parameter destructured
//! by a `let*` around the body ([`ParameterPatterns`]). Build-time user macros
//! therefore accept parameters such as `[path [term rest] & body]` and keyword
//! arguments `[label & {:keys [in noun]}]`.
//!
//! The grammar follows Clojure 1.12.5 `destructure`: vector patterns
//! `[binding* (& binding)? (:as name)?]` read positions with `nth` semantics (a
//! missing position is nil); map patterns take `:keys`, `:strs`, `:syms`, `:as`,
//! `:or` and explicit `binding key` entries, nested to any depth. An `:or` default
//! is evaluated only when the key is absent. A list value bound to a map pattern
//! (a rest parameter) is read as keyword arguments, or as its single map.
//!
//! The analyzer's compiled-pipeline expansion (`clojure-analyzer` `destructure`)
//! implements the same grammar syntactically and still rejects keyword arguments;
//! this module evaluates patterns directly because the interpreter holds values.
//! Differences from the JVM: malformed patterns fail when evaluated rather than
//! when compiled, qualified `:ns/keys` options are not supported, and an odd
//! keyword-argument list reports the key without a value.

use crate::{primitives, seq_items, Control, EvalError, Interp};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{pr_str, List, Scope, Value};
use std::rc::Rc;

/// Scope extended by a binding, or the failure.
type Bound = Result<Option<Rc<Scope>>, Control>;

/// One element of a vector pattern, in source order.
#[derive(Debug, PartialEq)]
pub(crate) enum Element<'f> {
    /// A positional binding, read by index.
    Positional(&'f SForm),
    /// The binding after `&`: the remaining items as a list, or nil.
    Rest(&'f SForm),
    /// The simple name after `:as`: the whole value.
    As(String),
}

/// Where a map-pattern read finds its key.
#[derive(Debug, PartialEq)]
pub(crate) enum Key<'f> {
    /// A key built from a `:keys`/`:strs`/`:syms` entry.
    Literal(Value),
    /// An explicit `binding key` entry; the key form is evaluated.
    Form(&'f SForm),
}

/// One read of a map pattern: the binding target and the key it reads.
#[derive(Debug, PartialEq)]
pub(crate) struct Read<'f> {
    /// The simple symbol or nested pattern receiving the value.
    pub(crate) target: SForm,
    /// The looked-up key.
    pub(crate) key: Key<'f>,
}

/// A parsed map pattern.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct MapPattern<'f> {
    /// The `:as` name, bound first to the (coerced) whole map.
    pub(crate) whole: Option<String>,
    /// The `:or` entries: local name and default form.
    pub(crate) defaults: Vec<(String, &'f SForm)>,
    /// The reads, in source order.
    pub(crate) reads: Vec<Read<'f>>,
}

/// A `destructuring:` error at `span`.
fn invalid(message: impl Into<String>, span: Span) -> EvalError {
    EvalError::at(format!("destructuring: {}", message.into()), span)
}

/// Name of an unqualified symbol form.
fn simple_name(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Some(&n.name),
        _ => None,
    }
}

/// Name of an unqualified keyword form.
fn keyword_named(form: &SForm) -> Option<&str> {
    match form.node.strip_meta() {
        Form::Keyword(n) if n.ns.is_none() => Some(&n.name),
        _ => None,
    }
}

/// Splits a vector pattern into its elements, validating the `&`/`:as` grammar.
///
/// # Errors
///
/// Returns a `destructuring:` error at the offending element when `&` or `:as`
/// lacks its operand, `:as` names no simple symbol, or a positional binding or a
/// second `&` follows the rest binding.
pub(crate) fn vector_elements(items: &[SForm]) -> Result<Vec<Element<'_>>, EvalError> {
    let mut elements = Vec::with_capacity(items.len());
    let mut cursor = items.iter();
    while let Some(item) = cursor.next() {
        let after_rest = elements.iter().any(|e| matches!(e, Element::Rest(_)));
        if simple_name(item) == Some("&") && !after_rest {
            elements.push(Element::Rest(operand(&mut cursor, item)?));
        } else if keyword_named(item) == Some("as") {
            let name = operand(&mut cursor, item)?;
            let name = simple_name(name)
                .ok_or_else(|| invalid(":as requer um símbolo simples", name.span))?;
            elements.push(Element::As(name.to_string()));
        } else if after_rest {
            return Err(invalid("só :as pode seguir o binding de &", item.span));
        } else {
            elements.push(Element::Positional(item));
        }
    }
    Ok(elements)
}

/// The form after the `&` or `:as` marker `at`.
fn operand<'f>(
    cursor: &mut std::slice::Iter<'f, SForm>,
    at: &SForm,
) -> Result<&'f SForm, EvalError> {
    cursor
        .next()
        .ok_or_else(|| invalid("falta o operando de & ou :as", at.span))
}

/// Builds the key and local symbol of one `:keys`/`:strs`/`:syms` entry.
fn named_read<'f>(option: &str, entry: &SForm) -> Result<Read<'f>, EvalError> {
    let name = match entry.node.strip_meta() {
        Form::Symbol(n) | Form::Keyword(n) if n.name != "&" => n.clone(),
        _ => return Err(invalid(format!(":{option} requer símbolos"), entry.span)),
    };
    let key = match option {
        "keys" => Value::keyword(name.clone()),
        "strs" => Value::str(name.to_string()),
        _ => Value::symbol(name.clone()),
    };
    let target = Spanned::new(Form::Symbol(Name::simple(name.name)), entry.span);
    Ok(Read {
        target,
        key: Key::Literal(key),
    })
}

/// Parses one keyword option (`:keys`, `:strs`, `:syms`, `:as`, `:or`) into `pattern`.
fn map_option<'f>(
    option: &str,
    value: &'f SForm,
    pattern: &mut MapPattern<'f>,
) -> Result<(), EvalError> {
    match (option, value.node.strip_meta()) {
        ("keys" | "strs" | "syms", Form::Vector(entries)) => {
            for entry in entries {
                pattern.reads.push(named_read(option, entry)?);
            }
        }
        ("as", _) => {
            let name = simple_name(value)
                .ok_or_else(|| invalid(":as requer um símbolo simples", value.span))?;
            pattern.whole = Some(name.to_string());
        }
        ("or", Form::Map(defaults)) => {
            for (name, default) in defaults {
                let name = simple_name(name)
                    .ok_or_else(|| invalid(":or requer símbolos como chaves", name.span))?;
                pattern.defaults.push((name.to_string(), default));
            }
        }
        ("keys" | "strs" | "syms" | "or", _) => {
            let shape = if option == "or" {
                "um mapa"
            } else {
                "um vetor de símbolos"
            };
            return Err(invalid(format!(":{option} requer {shape}"), value.span));
        }
        _ => {
            return Err(invalid(
                format!("opção de mapa não suportada :{option}"),
                value.span,
            ))
        }
    }
    Ok(())
}

/// Parses the entries of a map pattern.
///
/// # Errors
///
/// Returns a `destructuring:` error for a malformed option, an unsupported
/// keyword option, or a binding target that is neither a symbol nor a pattern.
pub(crate) fn map_pattern(entries: &[(SForm, SForm)]) -> Result<MapPattern<'_>, EvalError> {
    let mut pattern = MapPattern::default();
    for (target, value) in entries {
        if let Form::Keyword(n) = target.node.strip_meta() {
            map_option(&n.name, value, &mut pattern)?;
            continue;
        }
        if !matches!(
            target.node.strip_meta(),
            Form::Symbol(_) | Form::Vector(_) | Form::Map(_)
        ) {
            return Err(invalid(
                "binding de mapa deve ser símbolo ou padrão",
                target.span,
            ));
        }
        pattern.reads.push(Read {
            target: target.clone(),
            key: Key::Form(value),
        });
    }
    Ok(pattern)
}

/// Returns `value` as the map a map pattern reads.
///
/// A list (a rest parameter) of keyword arguments becomes a map, later keys
/// winning; a one-item list yields its item, an empty list an empty map. Other
/// values are returned unchanged.
///
/// # Errors
///
/// Returns an error naming the last key when the list has an odd length.
pub(crate) fn keyword_arguments(value: Value, span: Span) -> Result<Value, EvalError> {
    let Value::List(list) = value.unmeta() else {
        return Ok(value);
    };
    let items: Vec<Value> = list.iter().cloned().collect();
    match items.len() {
        0 => Ok(Value::Map(Rc::new(Vec::new()))),
        1 => Ok(items[0].clone()),
        n if n % 2 == 1 => Err(invalid(
            format!("argumento nomeado sem valor para {}", pr_str(&items[n - 1])),
            span,
        )),
        _ => Ok(primitives::hash_map_of(&items)),
    }
}

/// The value at `key` in `map`, or `None` when the key is absent.
fn lookup(map: &Value, key: &Value) -> Option<Value> {
    let map = map.unmeta();
    primitives::contains(map, key).then(|| primitives::get(map, key))
}

/// The remaining items after `index`, as a list, or nil when none remain.
fn remaining(items: &[Value], index: usize) -> Value {
    match items.get(index..) {
        Some(rest) if !rest.is_empty() => Value::List(List::from_vec(rest.to_vec())),
        _ => Value::Nil,
    }
}

/// Rewrites destructured `fn` parameters into generated simple parameters.
///
/// Each pattern parameter is replaced by a generated name; [`Self::wrap`] then
/// destructures every generated name in a `let*` around the method body.
#[derive(Default)]
pub(crate) struct ParameterPatterns {
    bindings: Vec<SForm>,
}

impl ParameterPatterns {
    /// Returns the parameter name for `param`, recording it when it is a pattern.
    ///
    /// INVARIANT: generated names contain a space, so no symbol the reader
    /// produces can capture or shadow them.
    pub(crate) fn name(&mut self, param: &SForm) -> String {
        if let Some(name) = simple_name(param) {
            return name.to_string();
        }
        let generated = format!("destructure {}", self.bindings.len() / 2);
        let local = Spanned::new(Form::Symbol(Name::simple(generated.clone())), param.span);
        self.bindings.extend([param.clone(), local]);
        generated
    }

    /// Returns `body`, wrapped in a destructuring `let*` when a pattern was recorded.
    pub(crate) fn wrap(self, body: &[SForm], span: Span) -> Vec<SForm> {
        if self.bindings.is_empty() {
            return body.to_vec();
        }
        let mut form = vec![
            Spanned::new(Form::sym("let*"), span),
            Spanned::new(Form::Vector(self.bindings), span),
        ];
        form.extend(body.iter().cloned());
        vec![Spanned::new(Form::List(form), span)]
    }
}

impl Interp {
    /// Binds `pattern` to `value`, returning `env` extended with each bound name.
    ///
    /// Names bind in source order, so a later name shadows an earlier one and
    /// `:or` defaults and explicit keys see the names bound before them.
    ///
    /// # Errors
    ///
    /// Returns a `destructuring:` error for a malformed pattern, a non-sequential
    /// value under a vector pattern, or odd keyword arguments; evaluation errors
    /// of keys and defaults propagate.
    pub(crate) fn bind_pattern(
        &mut self,
        pattern: &SForm,
        value: Value,
        env: Option<Rc<Scope>>,
    ) -> Bound {
        match pattern.node.strip_meta() {
            Form::Symbol(n) if n.ns.is_none() => {
                Ok(Some(Scope::child(env, vec![(n.name.clone(), value)])))
            }
            Form::Vector(items) => self.bind_vector(items, value, env, pattern.span),
            Form::Map(entries) => self.bind_map(entries, value, env, pattern.span),
            _ => Err(invalid(
                "binding deve ser símbolo simples, vetor ou mapa",
                pattern.span,
            )
            .into()),
        }
    }

    /// Binds a vector pattern to a sequential value: positional items (nil past the
    /// end), the `&` rest and the `:as` whole.
    fn bind_vector(
        &mut self,
        items: &[SForm],
        value: Value,
        env: Option<Rc<Scope>>,
        span: Span,
    ) -> Bound {
        let elements = vector_elements(items)?;
        let values = seq_items(&value)
            .ok_or_else(|| invalid(format!("{} não é sequencial", value.type_name()), span))?;
        let mut env = env;
        let mut index = 0;
        for element in elements {
            env = match element {
                Element::Positional(target) => {
                    index += 1;
                    let item = values.get(index - 1).cloned().unwrap_or(Value::Nil);
                    self.bind_pattern(target, item, env)?
                }
                Element::Rest(target) => {
                    self.bind_pattern(target, remaining(&values, index), env)?
                }
                Element::As(name) => Some(Scope::child(env, vec![(name, value.clone())])),
            };
        }
        Ok(env)
    }

    /// Binds a map pattern. The value is first coerced from keyword arguments; `:as`
    /// binds before the reads, and a missing key takes its `:or` default or nil.
    fn bind_map(
        &mut self,
        entries: &[(SForm, SForm)],
        value: Value,
        env: Option<Rc<Scope>>,
        span: Span,
    ) -> Bound {
        let pattern = map_pattern(entries)?;
        let map = keyword_arguments(value, span)?;
        let mut env = env;
        if let Some(name) = pattern.whole {
            env = Some(Scope::child(env, vec![(name, map.clone())]));
        }
        for read in &pattern.reads {
            let key = match &read.key {
                Key::Literal(key) => key.clone(),
                Key::Form(form) => self.eval(form, &env)?,
            };
            let item = match lookup(&map, &key) {
                Some(item) => item,
                None => self.default_for(&read.target, &pattern.defaults, &env)?,
            };
            env = self.bind_pattern(&read.target, item, env)?;
        }
        Ok(env)
    }

    /// Evaluates the `:or` default of a simple-symbol `target`, or returns nil.
    fn default_for(
        &mut self,
        target: &SForm,
        defaults: &[(String, &SForm)],
        env: &Option<Rc<Scope>>,
    ) -> Result<Value, Control> {
        let default =
            simple_name(target).and_then(|name| defaults.iter().find(|(local, _)| local == name));
        match default {
            Some((_, form)) => self.eval(form, env),
            None => Ok(Value::Nil),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/destructure/mod.rs"]
mod tests;
