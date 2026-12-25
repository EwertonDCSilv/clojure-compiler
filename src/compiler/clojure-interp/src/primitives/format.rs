//! `format` of the bootstrap `clojure.core` (#1221).
//!
//! Macros such as algo.monads' build names and messages with `format` while
//! they expand. [`format()`] implements the `java.util.Formatter` subset that
//! Clojure code uses: `%[flags][width][.precision]conversion` with the flags
//! `-` (left-justify), `0` (zero-pad), `+` and space (sign) and the conversions
//! `s`, `S`, `d`, `x`, `X`, `o`, `f`, `e`, `E`, `c`, `b`, `B`, `n` and `%`.
//!
//! As on the JVM in the root locale: `%s` prints `nil` as `null` and other
//! values as `str` does; precision truncates `%s`; `%f` and `%e` default to six
//! decimals and `%e` writes at least two exponent digits; `%x`/`%o` of a
//! negative long print its two's complement; `%b` is `false` only for nil and
//! false. Argument indexes (`%1$s`) and `%g` are not supported and fail, as do a
//! missing argument and a conversion of the wrong type.

use super::install_fn;
use crate::Interp;
use clojure_value::{str_text, Value};

/// Installs `format` into `it`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "format", |a| match a.split_first() {
        Some((Value::Str(pattern), args)) => format(pattern, args).map(Value::str),
        _ => Err("format: esperava uma string de formato".into()),
    });
}

/// One parsed `%` directive.
#[derive(Debug, Default, PartialEq)]
struct Spec {
    /// `-`: pad on the right.
    left: bool,
    /// `0`: pad numbers with zeros after the sign.
    zero: bool,
    /// `+`: always print the sign of a number.
    plus: bool,
    /// ` `: a space before a nonnegative number.
    space: bool,
    /// Minimum width, when given.
    width: Option<usize>,
    /// Precision, when given.
    precision: Option<usize>,
    /// The conversion character.
    conversion: char,
}

/// Formats `pattern` with `args`, as `(apply format pattern args)` does.
fn format(pattern: &str, args: &[Value]) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    let mut next_arg = args.iter();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let spec = parse_spec(&mut chars)?;
        match spec.conversion {
            '%' => out.push_str(&pad(&spec, "%".into())),
            'n' => out.push('\n'),
            _ => {
                let arg = next_arg
                    .next()
                    .ok_or_else(|| format!("format: falta argumento para %{}", spec.conversion))?;
                out.push_str(&pad(&spec, convert(&spec, arg)?));
            }
        }
    }
    Ok(out)
}

/// Parses the flags, width, precision and conversion after a `%`.
fn parse_spec(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Result<Spec, String> {
    let mut spec = Spec::default();
    while let Some(&flag) = chars.peek() {
        match flag {
            '-' => spec.left = true,
            '0' => spec.zero = true,
            '+' => spec.plus = true,
            ' ' => spec.space = true,
            _ => break,
        }
        chars.next();
    }
    spec.width = digits(chars);
    if chars.peek() == Some(&'.') {
        chars.next();
        spec.precision = Some(digits(chars).unwrap_or(0));
    }
    spec.conversion = chars
        .next()
        .ok_or_else(|| "format: diretiva incompleta no fim do formato".to_string())?;
    Ok(spec)
}

/// The decimal number at the front of `chars`, if any.
fn digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<usize> {
    let mut text = String::new();
    while let Some(&d) = chars.peek().filter(|d| d.is_ascii_digit()) {
        text.push(d);
        chars.next();
    }
    text.parse().ok()
}

/// The text of `arg` under `spec`'s conversion, before padding.
fn convert(spec: &Spec, arg: &Value) -> Result<String, String> {
    match spec.conversion {
        's' | 'S' => {
            let text = string_of(arg);
            let text = match spec.precision {
                Some(p) => text.chars().take(p).collect(),
                None => text,
            };
            Ok(if spec.conversion == 'S' {
                text.to_uppercase()
            } else {
                text
            })
        }
        'd' => integer(arg, spec.conversion).map(|n| signed(spec, n.to_string(), n < 0)),
        'x' => radix_bits(arg, 'x').map(|n| format!("{n:x}")),
        'X' => radix_bits(arg, 'X').map(|n| format!("{n:X}")),
        'o' => radix_bits(arg, 'o').map(|n| format!("{n:o}")),
        'f' => float(arg, 'f').map(|x| signed(spec, fixed(x, spec), x.is_sign_negative())),
        'e' | 'E' => float(arg, spec.conversion).map(|x| {
            let text = scientific(x, spec);
            let text = if spec.conversion == 'E' {
                text.to_uppercase()
            } else {
                text
            };
            signed(spec, text, x.is_sign_negative())
        }),
        'c' => character(arg).map(String::from),
        'b' | 'B' => {
            let truth = !matches!(arg, Value::Nil | Value::Bool(false));
            let text = truth.to_string();
            Ok(if spec.conversion == 'B' {
                text.to_uppercase()
            } else {
                text
            })
        }
        other => Err(format!(
            "format: conversão %{other} não suportada no bootstrap"
        )),
    }
}

/// What `%s` prints for `arg`: `null` for nil, otherwise `str`'s text.
fn string_of(arg: &Value) -> String {
    match arg {
        Value::Nil => "null".into(),
        other => str_text(other),
    }
}

/// The integer value of `arg` for conversion `c`, the integer of a boxed
/// Byte or BigInteger included.
fn integer(arg: &Value, c: char) -> Result<i128, String> {
    match arg {
        Value::Int(n) => Ok(i128::from(*n)),
        Value::BigInt(n) => Ok(*n),
        Value::Host(object) => match object.boxed_number() {
            Some(number) => integer(&number, c),
            None => Err(format!("format: %{c} não aceita {}", arg.type_name())),
        },
        other => Err(format!("format: %{c} não aceita {}", other.type_name())),
    }
}

/// The bits `%x`, `%X` and `%o` print for `arg`: a negative Byte's 8-bit and
/// any other integer's 64-bit two's complement, as `java.util.Formatter`
/// renders Byte and Long values (#1364).
fn radix_bits(arg: &Value, c: char) -> Result<u64, String> {
    let n = integer(arg, c)?;
    Ok(match super::numbers::is_byte(arg) {
        true => u64::from(n as u8),
        false => n as i64 as u64,
    })
}

/// The floating-point value of `arg` for conversion `c`.
fn float(arg: &Value, c: char) -> Result<f64, String> {
    match arg {
        Value::Float(x) => Ok(*x),
        other => Err(format!("format: %{c} não aceita {}", other.type_name())),
    }
}

/// The character of a `%c` argument: a char, or a code point given as a long.
fn character(arg: &Value) -> Result<char, String> {
    match arg {
        Value::Char(c) => Ok(*c),
        Value::Int(n) => u32::try_from(*n)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| format!("format: código de caractere inválido: {n}")),
        other => Err(format!("format: %c não aceita {}", other.type_name())),
    }
}

/// `x` in fixed notation with `spec`'s precision (six by default), unsigned.
fn fixed(x: f64, spec: &Spec) -> String {
    format!("{:.*}", spec.precision.unwrap_or(6), x.abs())
}

/// `x` in Java's scientific notation, `d.dddddde+XX`, unsigned.
fn scientific(x: f64, spec: &Spec) -> String {
    let text = format!("{:.*e}", spec.precision.unwrap_or(6), x.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let (sign, digits) = match exponent.strip_prefix('-') {
        Some(rest) => ('-', rest),
        None => ('+', exponent),
    };
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// Prefixes the unsigned number text `digits` with its sign under `spec`.
fn signed(spec: &Spec, digits: String, negative: bool) -> String {
    let digits = digits.trim_start_matches('-').to_string();
    let sign = if negative {
        "-"
    } else if spec.plus {
        "+"
    } else if spec.space {
        " "
    } else {
        ""
    };
    format!("{sign}{digits}")
}

/// Pads `text` to `spec`'s width: zeros after the sign, or spaces on the left
/// or, with `-`, on the right.
fn pad(spec: &Spec, text: String) -> String {
    let len = text.chars().count();
    let Some(width) = spec.width.filter(|w| *w > len) else {
        return text;
    };
    let fill = width - len;
    if spec.left {
        return format!("{text}{}", " ".repeat(fill));
    }
    if spec.zero && "dxXofeE".contains(spec.conversion) {
        let sign_len = usize::from(text.starts_with(['-', '+', ' ']));
        let (sign, rest) = text.split_at(sign_len);
        return format!("{sign}{}{rest}", "0".repeat(fill));
    }
    format!("{}{text}", " ".repeat(fill))
}

#[cfg(test)]
#[path = "../../tests/unit/format/mod.rs"]
mod tests;
