//! Symbol and keyword construction for interpreted code and build-time macro
//! expansion.

use clojure_syntax::Name;
use clojure_value::Value;

/// Constructs a symbol from one string, symbol, keyword or Var, as
/// `clojure.core/symbol` since Clojure 1.10 (a keyword keeps its namespace, a
/// Var gives its qualified name, as spec.alpha's `->sym` needs, #1255), or
/// from a namespace and name. Returns an error for unsupported arities or
/// argument types.
pub(super) fn symbol(args: &[Value]) -> Result<Value, String> {
    let name = match args {
        [Value::Symbol(name)] => return Ok(Value::Symbol(name.clone())),
        [Value::Keyword(name)] => name.as_ref().clone(),
        [Value::Var(var)] => Name::qualified(&*var.namespace.name, &*var.name),
        [Value::Str(text)] => parsed_name(text),
        [Value::Str(namespace), Value::Str(name)] => {
            Name::qualified(namespace.as_ref(), name.as_ref())
        }
        [Value::Nil, Value::Str(name)] => Name::simple(name.as_ref()),
        [_] => return Err("symbol requer string ou símbolo".into()),
        [_, _] => {
            return Err(
                "symbol: namespace e nome devem ser strings (namespace pode ser nil)".into(),
            )
        }
        _ => return Err("symbol requer 1 ou 2 argumentos".into()),
    };
    Ok(Value::symbol(name))
}

/// Constructs a keyword as `clojure.core/keyword`: a keyword is itself, a
/// symbol or a string `"ns/name"` keeps its namespace, two arguments are a
/// namespace (or nil) and a name, and any other single argument yields nil.
///
/// # Errors
///
/// Fails for two arguments that are not strings, the namespace possibly nil,
/// or for no argument or more than two.
pub(super) fn keyword(args: &[Value]) -> Result<Value, String> {
    let name = match args {
        [Value::Keyword(name)] => return Ok(Value::Keyword(name.clone())),
        [Value::Symbol(name)] => name.as_ref().clone(),
        [Value::Str(text)] => parsed_name(text),
        [_] => return Ok(Value::Nil),
        [Value::Str(namespace), Value::Str(name)] => {
            Name::qualified(namespace.as_ref(), name.as_ref())
        }
        [Value::Nil, Value::Str(name)] => Name::simple(name.as_ref()),
        [_, _] => {
            return Err(
                "keyword: namespace e nome devem ser strings (namespace pode ser nil)".into(),
            )
        }
        _ => return Err("keyword requer 1 ou 2 argumentos".into()),
    };
    Ok(Value::keyword(name))
}

/// The name a string `"ns/name"` or `"name"` denotes; `"/"` is unqualified.
fn parsed_name(text: &str) -> Name {
    match text.split_once('/') {
        Some((namespace, name)) if text != "/" => Name::qualified(namespace, name),
        _ => Name::simple(text),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/symbols/mod.rs"]
mod tests;
