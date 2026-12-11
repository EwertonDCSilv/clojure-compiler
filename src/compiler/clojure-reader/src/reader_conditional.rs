//! Reader conditionals `#?(...)` and `#?@(...)`, read as Clojure 1.12.5
//! `LispReader$ConditionalReader` does with `{:read-cond :allow}`.
//!
//! The native platform features are `:cljn` and `:clj`, and `:default` always
//! matches: native-specific branches can come first, and `.cljc` libraries keep
//! their JVM-dialect `:clj` code (ADR-0024). The first branch in source order
//! whose feature matches is selected. After it, the remaining forms are read and
//! dropped without further checks, as on the JVM. Every unselected form is still
//! read completely, but under suppression: a tagged literal or record constructor
//! reads as its value instead of failing (E0034) or being lowered, and its `#()`
//! placeholders still count toward the anonymous function's arity.
//!
//! The enclosing reader treats a conditional as trivia that may queue forms in
//! `Reader::pending`: one that selects nothing reads as nothing, `#?` queues the
//! selected form, and `#?@` queues the elements of the selected list or vector
//! into the enclosing collection. Whitespace and commas, but not comments, may
//! separate `#?` or `#?@` from its list. Native sources accept reader
//! conditionals in `.clj` files too, where Clojure/JVM `load` accepts them only
//! in `.cljc` files.
//!
//! Errors: E0041 for a missing list, a feature that is not a keyword, a reserved
//! feature (`:else`, `:none`) or a selected feature without a form; E0042 for
//! `#?@` outside any collection or whose value is not a list or vector; E0004
//! and E0005 for an unclosed or mismatched list; E0033 at the end of the source.
//! Unlike the JVM, `#?@` directly after a prefix such as `'` at the top level is
//! E0042.

use crate::{collect_pct, Reader};
use clojure_diagnostics::Diagnostic;
use clojure_syntax::{Form, SForm};

/// Unqualified feature keywords that select a branch in native sources.
const NATIVE_FEATURES: [&str; 3] = ["cljn", "clj", "default"];

/// Unqualified feature keywords that Clojure reserves and rejects.
const RESERVED_FEATURES: [&str; 2] = ["else", "none"];

/// Whether the unqualified feature keyword `name` selects a branch.
fn is_native_feature(name: &str) -> bool {
    NATIVE_FEATURES.contains(&name)
}

impl Reader<'_> {
    /// Reads the conditional whose `#?` is next and queues its selected forms.
    ///
    /// # Errors
    ///
    /// The module's E0041, E0042, E0004, E0005 and E0033 cases, and any error
    /// of a form read inside the conditional.
    pub(crate) fn read_conditional(&mut self) -> Result<(), Diagnostic> {
        let start = self.offset();
        self.bump(); // Consume '#'.
        self.bump(); // Consume '?'.
        let splicing = self.peek() == Some('@');
        if splicing {
            self.bump();
        }
        let text = self.text;
        let syntax = &text[start as usize..self.offset() as usize];
        self.skip_separators();
        match self.peek() {
            None => return Err(self.missing_form(syntax, self.span_from(start))),
            Some('(') => {}
            Some(_) => return Err(self.missing_list(syntax, start)),
        }
        let open = &text[start as usize..=self.offset() as usize];
        self.bump(); // Consume '('.
        self.coll_depth += 1;
        let selected = self.read_branches(start, open);
        self.coll_depth -= 1;
        let Some(form) = selected? else {
            return Ok(());
        };
        if splicing {
            return self.splice(form, start);
        }
        self.pending.push(form);
        Ok(())
    }

    /// Reads the feature/form pairs through `)` and returns the selected form.
    fn read_branches(&mut self, start: u32, open: &str) -> Result<Option<SForm>, Diagnostic> {
        let mut selected = None;
        while !self.at_coll_end(start, open, ')')? {
            if selected.is_some() {
                self.read_suppressed()?;
                continue;
            }
            let feature = self.read_form()?;
            if self.feature_matches(&feature)? {
                if self.at_coll_end(start, open, ')')? {
                    return Err(self.missing_value(&feature));
                }
                selected = Some(self.read_form()?);
            } else if self.at_coll_end(start, open, ')')? {
                return Ok(None);
            } else {
                self.read_suppressed()?;
            }
        }
        Ok(selected)
    }

    /// Reads and drops one unselected form, keeping its `#()` placeholders.
    fn read_suppressed(&mut self) -> Result<(), Diagnostic> {
        self.suppressed += 1;
        let form = self.read_form();
        self.suppressed -= 1;
        let form = form?;
        if let Some(args) = self.discarded_args.as_mut() {
            collect_pct(&form, &mut args.max_pos, &mut args.has_rest);
        }
        Ok(())
    }

    /// Whether the keyword `feature` selects its branch.
    ///
    /// # Errors
    ///
    /// E0041 when `feature` is not a keyword or is reserved.
    fn feature_matches(&self, feature: &SForm) -> Result<bool, Diagnostic> {
        let Form::Keyword(name) = &feature.node else {
            return Err(self.err(
                "E0041",
                format!(
                    "feature de reader conditional deve ser uma keyword, encontrado `{}`",
                    feature.node
                ),
                feature.span,
            ));
        };
        if name.ns.is_some() {
            return Ok(false);
        }
        if RESERVED_FEATURES.contains(&name.name.as_str()) {
            return Err(self.err(
                "E0041",
                format!(
                    "a feature `{}` é reservada em reader conditionals",
                    feature.node
                ),
                feature.span,
            ));
        }
        Ok(is_native_feature(&name.name))
    }

    /// Queues the elements of the selected list or vector `form` of the `#?@`
    /// that starts at `start`.
    ///
    /// # Errors
    ///
    /// E0042 when `form` is not a list or vector, or at the top level.
    fn splice(&mut self, form: SForm, start: u32) -> Result<(), Diagnostic> {
        let span = self.span_from(start);
        let items = match form.node.strip_meta() {
            Form::List(items) | Form::Vector(items) => items.clone(),
            other => {
                return Err(self.err(
                    "E0042",
                    format!("`#?@` exige uma lista ou um vetor, encontrado `{other}`"),
                    span,
                ))
            }
        };
        if self.coll_depth == 0 {
            return Err(self
                .err("E0042", "`#?@` não é permitido no nível superior", span)
                .with_help("use `#?@` dentro de uma lista, vetor, mapa ou conjunto"));
        }
        self.pending.extend(items.into_iter().rev());
        Ok(())
    }

    /// Builds E0041 when no list follows `syntax`, which starts at `start`.
    fn missing_list(&self, syntax: &str, start: u32) -> Diagnostic {
        self.err(
            "E0041",
            format!("`{syntax}` deve ser seguido de uma lista"),
            self.span_from(start),
        )
        .with_help(
            "escreva os pares feature/form entre parênteses, como em `#?(:clj 1 :default 2)`",
        )
    }

    /// Builds E0041 for the selected `feature`, which has no form after it.
    fn missing_value(&self, feature: &SForm) -> Diagnostic {
        self.err(
            "E0041",
            format!(
                "reader conditional sem form para a feature `{}`",
                feature.node
            ),
            feature.span,
        )
        .with_help("cada feature precisa de um form depois dela")
    }
}

#[cfg(test)]
#[path = "../tests/unit/reader_conditional/mod.rs"]
mod tests;
