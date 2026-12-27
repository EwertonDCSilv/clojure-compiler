//! The `clojure.core.async` `go` macro in compiled code (ADR-0023, #369).
//!
//! After [`crate::expand_all`], this pass rewrites every `(go body...)` of
//! the program into continuation-passing style with the rewrite shared with
//! the bootstrap interpreter, [`clojure_expand::go_blocks`] (#1247), which
//! documents the supported park positions and the E0100 rejections.
//!
//! The names `go`, `<!` and `>!` are recognized by the current namespace's
//! `:require` of `clojure.core.async` (alias, `:refer` or `:refer :all`) or by
//! full qualification; a local that shadows them is not distinguished.

use crate::refers::form_refers;
use crate::top_level::{form_aliases, form_ns};
use clojure_diagnostics::Diagnostic;
use clojure_expand::go_blocks::{AsyncNames, Rewriter, ASYNC_NS};
use clojure_syntax::SForm;

/// The names the `ns` form `form` gives to `clojure.core.async`.
fn async_names(form: &SForm) -> AsyncNames {
    let refers = form_refers(form);
    let all = refers.all.iter().any(|target| target == ASYNC_NS)
        && refers.omitted.get(ASYNC_NS).is_none_or(Vec::is_empty);
    let operators = ["go", "<!", ">!"];
    let referred = operators
        .into_iter()
        .filter(|name| {
            refers
                .names
                .get(*name)
                .is_some_and(|target| target == ASYNC_NS)
                || refers.all_targets(name).any(|target| target == ASYNC_NS)
        })
        .map(str::to_owned)
        .collect();
    AsyncNames {
        aliases: form_aliases(form)
            .into_iter()
            .filter(|(_, target)| target == ASYNC_NS)
            .map(|(alias, _)| alias)
            .collect(),
        referred,
        all,
    }
}

/// Rewrites every `go` block of the expanded top-level `forms`.
///
/// # Errors
///
/// E0100 for `<!`/`>!` in a position the rewrite does not support.
pub(crate) fn rewrite_program(forms: &[SForm]) -> Result<Vec<SForm>, Diagnostic> {
    let mut names = AsyncNames::default();
    let mut counter = 0;
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        if form_ns(form).is_some() {
            names = async_names(form);
            out.push(form.clone());
            continue;
        }
        let mut rewriter = Rewriter::new(&names, &mut counter);
        // Most forms have no block; scanning first avoids copying them.
        if rewriter.contains_go(form) {
            out.push(rewriter.walk(form)?);
        } else {
            out.push(form.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../tests/unit/go_blocks/mod.rs"]
mod tests;
