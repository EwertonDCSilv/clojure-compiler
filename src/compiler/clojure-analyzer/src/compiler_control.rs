//! Static compiler controls recognized during top-level analysis.
//!
//! Reflection warnings belong to the JVM compiler. Native builds consume the
//! corresponding source directive before collecting bindings or emitting code.

use crate::core_names::names_form;
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_syntax::{Form, SForm};

/// Removes top-level reflection controls and reports malformed directives.
pub(crate) fn strip_reflection_controls(forms: &mut Vec<SForm>, diags: &mut Diagnostics) {
    forms.retain(|form| {
        let Some(args) = reflection_control_args(form) else {
            return true;
        };
        if !matches!(args, [value] if matches!(value.node.strip_meta(), Form::Bool(_))) {
            diags.push(
                Diagnostic::error(
                    "E0100",
                    "set! *warn-on-reflection* requer um booleano literal",
                )
                .with_span(form.span),
            );
        }
        false
    });
}

/// Recognizes only assignments to the core compiler control, leaving other
/// assignments for ordinary analysis.
fn reflection_control_args(form: &SForm) -> Option<&[SForm]> {
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let [head, target, args @ ..] = items.as_slice() else {
        return None;
    };
    let (Form::Symbol(head), Form::Symbol(target)) =
        (head.node.strip_meta(), target.node.strip_meta())
    else {
        return None;
    };
    (names_form(head, "set!") && names_form(target, "*warn-on-reflection*")).then_some(args)
}

#[cfg(test)]
#[path = "../tests/unit/compiler_control/mod.rs"]
mod tests;
