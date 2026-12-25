//! The source position a macro call reports to its macro (#1065).
//!
//! On the JVM the reader attaches `:line` and `:column` metadata to every list
//! it reads, so a macro finds its call's position in `(meta &form)`, and
//! `*file*` names the file being compiled. `clojure.test/is` uses both to
//! report `FAIL in (test) (file.clj:line)`. The build-time expander gives a
//! macro the same view: `&form` carries the position of the call's span and
//! `*file*` the name its source was registered under.

use clojure_interp::Origins;
use clojure_span::SourceMap;
use clojure_syntax::{Name, SForm};
use clojure_value::Value;

/// A macro call as its macro sees it.
pub(super) struct CallSite {
    /// The `&form` value, with `{:line l :column c}` metadata, 1-based.
    pub(super) form: Value,
    /// The name of the call's source file, for `*file*`.
    pub(super) file: String,
}

/// The `&form` value and file of `call`, recording its collections in
/// `origins` so that pieces of `&form` the macro returns keep their spans.
///
/// INVARIANT: every span the expander handles comes from a source registered
/// in `sources`, as `build` reads each file into it before expanding.
pub(super) fn of(sources: &SourceMap, call: &SForm, origins: &mut Origins) -> CallSite {
    let position = sources.line_col(call.span.source, call.span.start);
    let meta = Value::Map(clojure_value::PMap::from_pairs(vec![
        (keyword("line"), Value::Int(i64::from(position.line))),
        (keyword("column"), Value::Int(i64::from(position.col))),
    ]));
    let plain = origins.value_of(call);
    CallSite {
        form: plain.with_meta(meta).unwrap_or(plain),
        file: sources.name(call.span.source).to_owned(),
    }
}

/// The unqualified keyword `name`.
fn keyword(name: &str) -> Value {
    Value::keyword(Name::simple(name))
}
