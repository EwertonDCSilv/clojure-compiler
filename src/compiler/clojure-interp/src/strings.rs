//! Build-time `clojure.string` for macro helpers (#429).
//!
//! Functions are stored under their qualified names (`clojure.string/join`),
//! which [`crate::Interp`] resolves through the current namespace's aliases, so
//! they never shadow `clojure.core` names such as `replace` or `reverse`.
//! Most are Rust natives. `replace` may call an interpreted function per match,
//! which a native cannot do, so it is written in [`STRINGS_CLJ`] over the
//! internal natives `__regex?`, `__regex-segments`, `__regex-expand` and
//! `__string-replace-all`.
//!
//! Regex arguments are matched by the build-time subset of [`crate::pattern`].
//! Semantics follow Clojure/JVM 1.12.5: `str` conversion of the subject, Java
//! `appendReplacement` for `$n` and `\` in replacement strings and
//! `Pattern.split` for `split`. Case mapping is Unicode's default mapping, as
//! Java's `toLowerCase`/`toUpperCase` in the root locale.

use crate::pattern::{Match, Pattern};
use crate::Interp;
use clojure_value::{NativeFn, Value};

/// Bootstrap source of `clojure.string/replace`.
pub const STRINGS_CLJ: &str = include_str!("strings.clj");

/// Signature of a `clojure.string` native.
type Native = fn(&[Value]) -> Result<Value, String>;

/// The natives installed under qualified names.
const QUALIFIED: [(&str, Native); 11] = [
    ("clojure.string/lower-case", lower_case),
    ("clojure.string/capitalize", capitalize),
    ("clojure.string/upper-case", upper_case),
    ("clojure.string/trim", trim),
    ("clojure.string/blank?", blank),
    ("clojure.string/starts-with?", starts_with),
    ("clojure.string/ends-with?", ends_with),
    ("clojure.string/includes?", includes),
    ("clojure.string/join", join),
    ("clojure.string/split", split),
    ("__string-replace-all", replace_all),
];

/// Installs the `clojure.string` natives and the internal helpers of `replace`.
pub(crate) fn install(it: &mut Interp) {
    let natives = QUALIFIED.iter().copied().chain([
        ("__regex?", is_regex as Native),
        ("__regex-segments", regex_segments),
        ("__regex-expand", regex_expand),
    ]);
    for (name, f) in natives {
        it.define(name, Value::Native(NativeFn::new(name, f)));
    }
}

/// Evaluates [`STRINGS_CLJ`] and stores it as `clojure.string/replace`.
///
/// # Errors
///
/// Returns the evaluation message of the embedded source.
pub(crate) fn load_bootstrap(it: &mut Interp) -> Result<(), String> {
    let replace = it
        .eval_source("strings.clj", STRINGS_CLJ)
        .map_err(|e| e.msg)?;
    it.define("clojure.string/replace", replace);
    Ok(())
}

/// `str` conversion: nil is empty, a regex is its source, and any other
/// value its [`clojure_value::str_text`].
fn str_of(value: &Value) -> String {
    match value {
        Value::Nil => String::new(),
        Value::Regex(source) => source.to_string(),
        Value::Float(x) => clojure_value::double_str_text(*x),
        other => clojure_value::str_text(other),
    }
}

/// The arguments as an array of exactly `N`, or an arity error.
fn arity<'a, const N: usize>(name: &str, args: &'a [Value]) -> Result<&'a [Value; N], String> {
    args.try_into()
        .map_err(|_| format!("clojure.string/{name}: aridade errada: {} args", args.len()))
}

/// The text of a string argument, or a type error.
fn string<'a>(name: &str, value: &'a Value) -> Result<&'a str, String> {
    match value {
        Value::Str(s) => Ok(s),
        other => Err(format!(
            "clojure.string/{name}: esperava string, recebeu {}",
            other.type_name()
        )),
    }
}

/// `lower-case` of the `str` conversion (Unicode default mapping).
fn lower_case(args: &[Value]) -> Result<Value, String> {
    let [s] = arity("lower-case", args)?;
    Ok(Value::str(str_of(s).to_lowercase()))
}

/// `upper-case` of the `str` conversion (Unicode default mapping).
fn upper_case(args: &[Value]) -> Result<Value, String> {
    let [s] = arity("upper-case", args)?;
    Ok(Value::str(str_of(s).to_uppercase()))
}

/// `capitalize`: the first UTF-16 unit upper-cased and the rest lower-cased,
/// or the whole text upper-cased when it is shorter than two units, as
/// Clojure's `(subs s 0 1)` split does (#1224).
fn capitalize(args: &[Value]) -> Result<Value, String> {
    let [s] = arity("capitalize", args)?;
    let units: Vec<u16> = str_of(s).encode_utf16().collect();
    let Some((first, rest)) = units.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return Ok(Value::str(String::from_utf16_lossy(&units).to_uppercase()));
    };
    let head = String::from_utf16_lossy(std::slice::from_ref(first)).to_uppercase();
    Ok(Value::str(
        head + &String::from_utf16_lossy(rest).to_lowercase(),
    ))
}

/// `trim` removes the whitespace the runtime's `__cljn-str-trim` removes at
/// both ends: ASCII space, `\t` through `\r` and U+001C through U+001F. A
/// string without any is returned itself.
fn trim(args: &[Value]) -> Result<Value, String> {
    let [s] = arity("trim", args)?;
    let text = string("trim", s)?;
    let kept = text.trim_matches(is_trimmed_space);
    Ok(match kept.len() == text.len() {
        true => s.clone(),
        false => Value::str(kept),
    })
}

/// Whether `c` is whitespace that `trim` removes.
fn is_trimmed_space(c: char) -> bool {
    c == ' ' || ('\t'..='\r').contains(&c) || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `blank?`: nil, or a string of whitespace only.
fn blank(args: &[Value]) -> Result<Value, String> {
    let [s] = arity("blank?", args)?;
    let blank = match s {
        Value::Nil => true,
        other => string("blank?", other)?.chars().all(char::is_whitespace),
    };
    Ok(Value::Bool(blank))
}

/// Applies `test` to the two string arguments of `name`.
fn affix(name: &str, args: &[Value], test: fn(&str, &str) -> bool) -> Result<Value, String> {
    let [s, part] = arity(name, args)?;
    Ok(Value::Bool(test(string(name, s)?, string(name, part)?)))
}

/// `starts-with?`.
fn starts_with(args: &[Value]) -> Result<Value, String> {
    affix("starts-with?", args, |s, p| s.starts_with(p))
}

/// `ends-with?`.
fn ends_with(args: &[Value]) -> Result<Value, String> {
    affix("ends-with?", args, |s, p| s.ends_with(p))
}

/// `includes?`.
fn includes(args: &[Value]) -> Result<Value, String> {
    affix("includes?", args, |s, p| s.contains(p))
}

/// `(join coll)` and `(join separator coll)`; each element is `str`-converted.
fn join(args: &[Value]) -> Result<Value, String> {
    let (separator, coll) = match args {
        [coll] => (String::new(), coll),
        [separator, coll] => (str_of(separator), coll),
        _ => {
            return Err(format!(
                "clojure.string/join: aridade errada: {} args",
                args.len()
            ))
        }
    };
    let items = crate::seq_items(coll)
        .ok_or_else(|| format!("clojure.string/join: não é coleção: {}", coll.type_name()))?;
    let parts: Vec<String> = items.iter().map(str_of).collect();
    Ok(Value::str(parts.join(&separator)))
}

/// Compiles a regex argument with the build-time subset.
fn compiled(name: &str, value: &Value) -> Result<Pattern, String> {
    match value {
        Value::Regex(source) => Pattern::compile(source),
        other => Err(format!(
            "clojure.string/{name}: esperava regex, recebeu {}",
            other.type_name()
        )),
    }
}

/// The characters `start..end` as a string.
fn slice(text: &[char], start: usize, end: usize) -> Value {
    Value::str(text[start..end].iter().collect::<String>())
}

/// `(split s re)` and `(split s re limit)` with `java.util.regex.Pattern.split`
/// semantics: no leading empty piece for a zero-width match at the start, at
/// most `limit` pieces when positive, trailing empties removed when zero.
fn split(args: &[Value]) -> Result<Value, String> {
    let (s, re, limit) = match args {
        [s, re] => (s, re, 0),
        [s, re, Value::Int(limit)] => (s, re, *limit),
        _ => {
            return Err(format!(
                "clojure.string/split: aridade errada: {} args",
                args.len()
            ))
        }
    };
    let text: Vec<char> = string("split", s)?.chars().collect();
    let pieces = split_pieces(&compiled("split", re)?, &text, limit);
    Ok(Value::Vector(clojure_value::PVec::from(pieces)))
}

/// Pieces of `text` around the matches of `pattern`, with the `limit` rules of
/// `Pattern.split`.
fn split_pieces(pattern: &Pattern, text: &[char], limit: i64) -> Vec<Value> {
    let limited = limit > 0;
    let mut pieces = Vec::new();
    let mut index = 0;
    for found in pattern.find_all(text) {
        let Some((start, end)) = found[0] else {
            continue;
        };
        if limited && pieces.len() as i64 >= limit - 1 {
            break;
        }
        if index == 0 && start == 0 && start == end {
            continue;
        }
        pieces.push(slice(text, index, start));
        index = end;
    }
    if index == 0 && pieces.is_empty() {
        return vec![slice(text, 0, text.len())];
    }
    pieces.push(slice(text, index, text.len()));
    if limit == 0 {
        while pieces.len() > 1 && matches!(pieces.last(), Some(Value::Str(s)) if s.is_empty()) {
            pieces.pop();
        }
    }
    pieces
}

/// Literal replacement of every occurrence (`String.replace` of a
/// `CharSequence` or `char` pattern).
fn replace_all(args: &[Value]) -> Result<Value, String> {
    let [s, from, to] = arity("replace", args)?;
    let (s, from, to) = (
        string("replace", s)?,
        string("replace", from)?,
        string("replace", to)?,
    );
    Ok(Value::str(s.replace(from, to)))
}

/// `__regex?`: whether the single argument is a regex.
fn is_regex(args: &[Value]) -> Result<Value, String> {
    Ok(Value::Bool(matches!(args, [Value::Regex(_)])))
}

/// `(__regex-segments re s)`: the text between matches as strings, and each
/// match as a vector of the whole match and its groups (nil when a group did
/// not participate), in order.
fn regex_segments(args: &[Value]) -> Result<Value, String> {
    let [re, s] = arity("replace", args)?;
    let pattern = compiled("replace", re)?;
    let text: Vec<char> = string("replace", s)?.chars().collect();
    let mut segments = Vec::new();
    let mut index = 0;
    for found in pattern.find_all(&text) {
        let Some((start, end)) = found[0] else {
            continue;
        };
        segments.push(slice(&text, index, start));
        segments.push(groups_value(&text, &found));
        index = end;
    }
    segments.push(slice(&text, index, text.len()));
    Ok(Value::Vector(clojure_value::PVec::from(segments)))
}

/// A match as a vector of its group texts, nil for a group that did not participate.
fn groups_value(text: &[char], found: &Match) -> Value {
    let groups = found
        .iter()
        .map(|span| span.map_or(Value::Nil, |(start, end)| slice(text, start, end)))
        .collect::<clojure_value::PVec>();
    Value::Vector(groups)
}

/// `(__regex-expand groups replacement)`: Java `appendReplacement`, where
/// `$n` inserts group `n` (more digits while the group exists) and `\c`
/// inserts `c` literally.
fn regex_expand(args: &[Value]) -> Result<Value, String> {
    let [Value::Vector(groups), replacement] = arity("replace", args)? else {
        return Err("clojure.string/replace: grupos inválidos".into());
    };
    let mut out = String::new();
    let mut chars = string("replace", replacement)?.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(
                chars
                    .next()
                    .ok_or("clojure.string/replace: `\\` no fim da substituição")?,
            ),
            '$' => {
                let index = group_reference(&mut chars, groups.len())?;
                out.push_str(&str_of(&groups[index]));
            }
            c => out.push(c),
        }
    }
    Ok(Value::str(out))
}

/// Reads the group number after `$`, extending it while the group exists.
fn group_reference(
    chars: &mut std::iter::Peekable<std::str::Chars>,
    group_count: usize,
) -> Result<usize, String> {
    let first = chars
        .next()
        .and_then(|c| c.to_digit(10))
        .ok_or("clojure.string/replace: referência de grupo ilegal")? as usize;
    if first >= group_count {
        return Err(format!("clojure.string/replace: grupo {first} inexistente"));
    }
    let mut index = first;
    while let Some(digit) = chars.peek().and_then(|c| c.to_digit(10)) {
        let longer = index * 10 + digit as usize;
        if longer >= group_count {
            break;
        }
        index = longer;
        chars.next();
    }
    Ok(index)
}
