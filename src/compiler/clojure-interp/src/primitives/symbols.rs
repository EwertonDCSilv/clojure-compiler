//! Symbol construction for interpreted code and build-time macro expansion.

use clojure_syntax::Name;
use clojure_value::Value;

/// Constructs a symbol from one string or symbol, or a namespace and name.
/// Returns an error for unsupported arities or argument types.
pub(super) fn symbol(args: &[Value]) -> Result<Value, String> {
    let name = match args {
        [Value::Symbol(name)] => return Ok(Value::Symbol(name.clone())),
        [Value::Str(text)] => match text.split_once('/') {
            Some((namespace, name)) if text.as_ref() != "/" => Name::qualified(namespace, name),
            _ => Name::simple(text.as_ref()),
        },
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
