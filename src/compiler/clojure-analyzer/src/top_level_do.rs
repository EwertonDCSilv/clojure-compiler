//! Splicing of top-level `do` forms into the top-level sequence (#967).
//!
//! The JVM compiler treats each form of a top-level `do` as a top-level form:
//! it compiles and evaluates them in order, so a `def` inside the `do` is
//! allowed and visible to the forms after it. Macros rely on this when they
//! expand to `(do (def ...) ...)`, as `deftest` and other definition macros do.
//!
//! Splicing runs before core-macro expansion, so every later top-level pass
//! (protocol extensions, `defonce`, signature collection) sees the spliced
//! forms, and once more after it, for a core macro that expands to a `do` of
//! definitions such as `declare` (#1232). The build-time user-macro expander applies the same rule to the
//! forms it expands. A `do` in any other position is left unchanged, so a
//! `def` inside it keeps the E0100 diagnostic.

use clojure_syntax::{Form, SForm};

/// Replaces every top-level `(do form...)` by its forms, recursively.
///
/// Forms keep their spans and order; a nested top-level `do` is spliced too,
/// and an empty `(do)` contributes no form, since a top-level value is
/// discarded. Only the unqualified special form `do` is spliced.
pub fn splice_top_level_do(forms: &[SForm]) -> Vec<SForm> {
    let mut spliced = Vec::with_capacity(forms.len());
    for form in forms {
        push_spliced(form, &mut spliced);
    }
    spliced
}

/// The forms of a top-level `(do form...)`, or `None` for any other form.
pub fn top_level_do_body(form: &SForm) -> Option<&[SForm]> {
    let Form::List(items) = &form.node else {
        return None;
    };
    let (head, body) = items.split_first()?;
    match &head.node {
        Form::Symbol(name) if name.ns.is_none() && name.name == "do" => Some(body),
        _ => None,
    }
}

/// Appends `form` to `out`, or the spliced forms of a top-level `do`.
fn push_spliced(form: &SForm, out: &mut Vec<SForm>) {
    match top_level_do_body(form) {
        Some(body) => body.iter().for_each(|item| push_spliced(item, out)),
        None => out.push(form.clone()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/top_level_do/mod.rs"]
mod tests;
