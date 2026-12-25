//! The `case` macro (issues #228 and #1232).
//!
//! `(case e test then ... default?)` expands as Clojure 1.12.5 does: the
//! expression is bound once to a `G__N` local and dispatched by the
//! `case*` special form over the table [`case_table::build`] computes,
//!
//! ```text
//! (clojure.core/let [G__1 e]
//!   (case* G__1 shift mask default {key [test then] ...} :compact :int))
//! ```
//!
//! A list test matches any of its elements, each one a table entry with the
//! same result. Without a default, the default throws
//! `(java.lang.IllegalArgumentException. (str "No matching clause: " G__1))`,
//! the JVM's exception and message. `(case e)` and `(case e default)` have no
//! table and bind the local around the default alone.
//!
//! A constant that two clauses test, also inside list tests, is rejected as
//! the JVM rejects it at expansion: the call stays unexpanded and [`error`]
//! reports E0117 (#1202). A ratio, BigInt or BigDecimal constant is first
//! normalized to the number it reads as, as the JVM sees it: `2/4` is `1/2`,
//! `4/2` is `2` and `1e3M` prints as `1E+3M` (#1251). When the table cannot
//! be computed because a constant's JVM hash is not reproduced (a regex, a
//! number beyond `i128`), the local is
//! compared with `=` against each quoted constant in a
//! linear `if` chain ending in the same default, with the same results.
//! [`super::case_star`] later lowers `case*` to that chain as well: the table
//! is the printed contract of `macroexpand`, not a native dispatch.

use super::case_table::{self, Table};
use super::exact_number::Exact;
use super::Gensym;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{BigNumber, Form, Name, SForm};

/// Expands `(case args...)`, or returns `None` without an expression or with
/// a duplicate test constant, which [`error`] reports.
pub fn expand(args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let (expr, rest) = args.split_first()?;
    if case_table::duplicate(&split_clauses(rest)).is_some() {
        return None;
    }
    let b = Builder {
        span,
        local: Spanned::new(Form::sym(&gensym("G__")), span),
    };
    let default = match rest.chunks_exact(2).remainder() {
        [default] => default.clone(),
        _ => b.no_matching_clause(),
    };
    let clauses = split_clauses(rest);
    let body = if clauses.is_empty() {
        default
    } else {
        b.dispatch(clauses, default)
    };
    let binding = b.vector(vec![b.local.clone(), expr.clone()]);
    Some(b.list(vec![b.core("let"), binding, body]))
}

/// E0117 for a `case` call that [`expand`] left unexpanded: at the repeated
/// test constant, as the JVM's `Duplicate case test constant`, or at the call
/// without an expression.
pub fn error(args: &[SForm], span: Span) -> Diagnostic {
    let repeated = args
        .split_first()
        .and_then(|(_, rest)| case_table::duplicate(&split_clauses(rest)).cloned());
    match repeated {
        Some(test) => Diagnostic::error(
            "E0117",
            format!("constante de teste duplicada no case: {}", test.node),
        )
        .with_span(test.span),
        None => Diagnostic::error("E0117", "case requer uma expressão").with_span(span),
    }
}

/// One `(constant, result)` pair per constant, a list test contributing one
/// pair per element, in source order. A ratio, BigInt or BigDecimal literal,
/// which the reader writes as a constructor call, is one constant, normalized
/// by [`constant`].
fn split_clauses(rest: &[SForm]) -> Vec<(SForm, SForm)> {
    rest.chunks_exact(2)
        .flat_map(|pair| match pair[0].node.strip_meta() {
            Form::List(items) if BigNumber::of(pair[0].node.strip_meta()).is_none() => items
                .iter()
                .map(|item| (constant(item), pair[1].clone()))
                .collect::<Vec<_>>(),
            _ => vec![(constant(&pair[0]), pair[1].clone())],
        })
        .collect()
}

/// The test constant `test`, a ratio, BigInt or BigDecimal literal replaced
/// by the literal of the number it reads as.
fn constant(test: &SForm) -> SForm {
    Exact::of(&test.node).map_or_else(|| test.clone(), |exact| exact.form(test.span))
}

/// Builds the forms of one expansion around its `G__N` local.
struct Builder {
    span: Span,
    local: SForm,
}

impl Builder {
    /// The `case*` form over the table of `clauses`, or the linear chain.
    fn dispatch(&self, clauses: Vec<(SForm, SForm)>, default: SForm) -> SForm {
        let mut collision = |bucket: &[(SForm, SForm)]| self.collision(bucket, &default);
        match case_table::build(clauses.clone(), &mut collision) {
            Some(table) => self.case_star(&table, default),
            None => self.chain(&clauses, default),
        }
    }

    /// `(case* G shift mask default imap switch-type test-type skip-check?)`;
    /// the `:int` test type has no `skip-check` operand.
    fn case_star(&self, table: &Table, default: SForm) -> SForm {
        let imap = table
            .entries
            .iter()
            .map(|entry| {
                let pair = self.vector(vec![entry.test.clone(), entry.then.clone()]);
                (self.int(entry.key), pair)
            })
            .collect();
        let switch = if table.layout.compact {
            "compact"
        } else {
            "sparse"
        };
        let mut items = vec![
            self.sym("case*"),
            self.local.clone(),
            self.int(table.layout.shift),
            self.int(table.layout.mask),
            default,
            Spanned::new(Form::Map(imap), self.span),
            self.keyword(switch),
            self.keyword(table.test_type.name()),
        ];
        if table.test_type != case_table::TestType::Int {
            items.push(self.skip_check(&table.skip_check));
        }
        self.list(items)
    }

    /// `nil` for no collision, otherwise the set of colliding keys.
    fn skip_check(&self, keys: &[i64]) -> SForm {
        if keys.is_empty() {
            return Spanned::new(Form::Nil, self.span);
        }
        let items = keys.iter().map(|key| self.int(*key)).collect();
        Spanned::new(Form::Set(items), self.span)
    }

    /// The JVM's merged result of colliding clauses:
    /// `(clojure.core/condp clojure.core/= G 'test then ... default)`.
    fn collision(&self, bucket: &[(SForm, SForm)], default: &SForm) -> SForm {
        let mut items = vec![self.core("condp"), self.core("="), self.local.clone()];
        for (test, then) in bucket {
            items.extend([self.quote(test), then.clone()]);
        }
        items.push(default.clone());
        self.list(items)
    }

    /// `(if (clojure.core/= G 'test) then ...)` over `clauses`, ending in
    /// `default`.
    fn chain(&self, clauses: &[(SForm, SForm)], default: SForm) -> SForm {
        clauses
            .iter()
            .rev()
            .fold(default, |otherwise, (test, then)| {
                let equals = self.list(vec![self.core("="), self.local.clone(), self.quote(test)]);
                self.list(vec![self.sym("if"), equals, then.clone(), otherwise])
            })
    }

    /// `(throw (java.lang.IllegalArgumentException. (clojure.core/str
    /// "No matching clause: " G)))`.
    fn no_matching_clause(&self) -> SForm {
        let message = Spanned::new(Form::Str("No matching clause: ".into()), self.span);
        let text = self.list(vec![self.core("str"), message, self.local.clone()]);
        let class = self.sym("java.lang.IllegalArgumentException.");
        let exception = self.list(vec![class, text]);
        self.list(vec![self.sym("throw"), exception])
    }

    /// `(quote form)`.
    fn quote(&self, form: &SForm) -> SForm {
        self.list(vec![self.sym("quote"), form.clone()])
    }

    /// Integer literal at the expansion span.
    fn int(&self, value: i64) -> SForm {
        Spanned::new(Form::Int(value), self.span)
    }

    /// Unqualified keyword at the expansion span.
    fn keyword(&self, name: &str) -> SForm {
        Spanned::new(Form::Keyword(Name::simple(name)), self.span)
    }

    /// Unqualified symbol at the expansion span.
    fn sym(&self, name: &str) -> SForm {
        Spanned::new(Form::sym(name), self.span)
    }

    /// `clojure.core/<name>` at the expansion span.
    fn core(&self, name: &str) -> SForm {
        Spanned::new(
            Form::Symbol(Name::qualified("clojure.core", name)),
            self.span,
        )
    }

    /// List form at the expansion span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// Vector form at the expansion span.
    fn vector(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::Vector(items), self.span)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/case/mod.rs"]
mod tests;
