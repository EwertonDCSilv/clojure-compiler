//! Record fields read through interop, `(.field r)` (issue #391).
//!
//! On the JVM a `defrecord` is a class whose fields are public, so code such as
//! Pedestal's `print-method` for `Interceptor` reads them with `(.name i)`. A
//! native record keeps its fields in its map, so [`Analyzer::analyze_interop`]
//! asks this module first: `(.member target)` with no arguments, where `member`
//! is not a registered host instance method but is a field of some record of the
//! program, becomes `(clojure.core/__cljn-record-field target :member)`. That
//! function returns the field of a record that has it and throws otherwise, so
//! the read does not depend on a type hint. A registered host member of the same
//! name keeps the registry lowering.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::host_classes::{has_instance_method, JdkEmulation};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Whether `(.member target)` with `arity` arguments reads a record field: no
/// host instance method that resolves under `emulation` claims it and `fields`
/// (all record fields) contains it.
fn reads_record_field(
    member: &str,
    arity: usize,
    fields: &std::collections::HashSet<String>,
    emulation: JdkEmulation,
) -> bool {
    arity == 0 && !has_instance_method(member, 0, emulation) && fields.contains(member)
}

/// `(clojure.core/__cljn-record-field target :field)` at `span`.
fn field_read(target: &SForm, field: &str, span: Span) -> SForm {
    let head = Form::Symbol(Name::qualified("clojure.core", "__cljn-record-field"));
    let key = Form::Keyword(Name::simple(field));
    Spanned::new(
        Form::List(vec![
            Spanned::new(head, span),
            target.clone(),
            Spanned::new(key, span),
        ]),
        span,
    )
}

impl Analyzer<'_> {
    /// Analyzes `(.member target)` as a read of record field `member`, or returns
    /// `None` to leave the form to the host-class registry. `args` includes the
    /// target.
    ///
    /// # Errors
    ///
    /// Analysis errors of the target.
    pub(crate) fn analyze_record_field_read(
        &mut self,
        member: &str,
        args: &[SForm],
        span: Span,
    ) -> Option<Result<Ast, Diagnostic>> {
        let (target, rest) = args.split_first()?;
        if !reads_record_field(member, rest.len(), self.record_fields, self.jdk_emulation) {
            return None;
        }
        Some(self.analyze(&field_read(target, member, span), false))
    }
}

#[cfg(test)]
#[path = "../tests/unit/record_fields/mod.rs"]
mod tests;
