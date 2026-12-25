//! Tests attached to a definition through `:test` metadata (#1093).
//!
//! On the JVM, `(defn ^{:test f} name ...)` stores `f` in the Var's metadata,
//! where `clojure.test` finds it; `defspec` of test.check defines its tests
//! this way. Native Vars have no runtime metadata (#920), so the expander lifts
//! the `:test` value out of the name's metadata into a registration call:
//!
//! ```text
//! (defn ^{:test f} name ...)
//! => (do (defn name ...)
//!        (clojure.core/__cljn-register-var-test!
//!          {:ns 'ns :name 'name :var (var name) :test f}))
//! ```
//!
//! The lifted `f` is then expanded like any other form. These helpers only
//! rewrite forms; the registry lives in the compiled core.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

use super::definition::head_is;

/// The definition heads whose name metadata the JVM evaluates into the Var.
const TEST_DEFINITION_HEADS: [&str; 3] = ["def", "defn", "defn-"];

/// Rewrites `form`, a `def`, `defn` or `defn-` whose name carries `:test`
/// metadata in namespace `namespace`, into the definition without that key
/// followed by the registration of its test. `None` for any other form.
pub(super) fn lift(form: &SForm, namespace: &str) -> Option<SForm> {
    if !head_is(form, &TEST_DEFINITION_HEADS) {
        return None;
    }
    let Form::List(items) = form.node.strip_meta() else {
        return None;
    };
    let (bare_name, test) = take_test(items.get(1)?)?;
    let Form::Symbol(name) = bare_name.node.strip_meta() else {
        return None;
    };
    let simple = name.name.clone();
    let mut definition = items.clone();
    definition[1] = bare_name;
    let span = form.span;
    let registration = registration(namespace, &simple, test, span);
    Some(list(
        vec![
            symbol(Name::simple("do"), span),
            Spanned::new(Form::List(definition), span),
            registration,
        ],
        span,
    ))
}

/// The forms of `forms` with every top-level test definition lifted by
/// [`lift`], for namespaces the expander otherwise leaves untouched.
pub(super) fn lift_all(forms: Vec<SForm>, namespace: &str) -> Vec<SForm> {
    forms
        .into_iter()
        .map(|form| lift(&form, namespace).unwrap_or(form))
        .collect()
}

/// Splits `name` into the name without its `:test` metadata entry and the
/// entry's value, or `None` when no metadata layer of `name` has the key.
/// A metadata map left empty is removed.
fn take_test(name: &SForm) -> Option<(SForm, SForm)> {
    let Form::Meta { meta, form } = &name.node else {
        return None;
    };
    if let Some((rest, test)) = without_test_key(meta) {
        let inner = (**form).clone();
        let bare = match rest {
            Some(rest) => rewrap(rest, inner, name.span),
            None => inner,
        };
        return Some((bare, test));
    }
    let (inner, test) = take_test(form)?;
    Some((rewrap((**meta).clone(), inner, name.span), test))
}

/// The metadata map `meta` without its `:test` pair, `None` when it becomes
/// empty, and the pair's value; `None` overall when `meta` has no such key.
fn without_test_key(meta: &SForm) -> Option<(Option<SForm>, SForm)> {
    let Form::Map(pairs) = &meta.node else {
        return None;
    };
    let index = pairs.iter().position(|(key, _)| is_test_key(key))?;
    let mut rest = pairs.clone();
    let (_, test) = rest.remove(index);
    let remaining = (!rest.is_empty()).then(|| Spanned::new(Form::Map(rest), meta.span));
    Some((remaining, test))
}

/// Whether `key` is the unqualified keyword `:test`.
fn is_test_key(key: &SForm) -> bool {
    matches!(&key.node, Form::Keyword(k) if k.ns.is_none() && k.name == "test")
}

/// The form `^meta form`.
fn rewrap(meta: SForm, form: SForm, span: Span) -> SForm {
    let node = Form::Meta {
        meta: Box::new(meta),
        form: Box::new(form),
    };
    Spanned::new(node, span)
}

/// `(clojure.core/__cljn-register-var-test! {:ns 'ns :name 'name :var (var name) :test test})`.
fn registration(namespace: &str, name: &str, test: SForm, span: Span) -> SForm {
    let entry = [
        ("ns", quoted(Name::simple(namespace), span)),
        ("name", quoted(Name::simple(name), span)),
        ("var", var_of(name, span)),
        ("test", test),
    ]
    .into_iter()
    .map(|(key, value)| (keyword(key, span), value))
    .collect();
    let register = Name::qualified("clojure.core", "__cljn-register-var-test!");
    list(
        vec![symbol(register, span), Spanned::new(Form::Map(entry), span)],
        span,
    )
}

/// `(var name)` for the simple `name`.
fn var_of(name: &str, span: Span) -> SForm {
    list(
        vec![
            symbol(Name::simple("var"), span),
            symbol(Name::simple(name), span),
        ],
        span,
    )
}

/// `(quote name)`.
fn quoted(name: Name, span: Span) -> SForm {
    list(
        vec![symbol(Name::simple("quote"), span), symbol(name, span)],
        span,
    )
}

/// The unqualified keyword `:name`.
fn keyword(name: &str, span: Span) -> SForm {
    Spanned::new(Form::Keyword(Name::simple(name)), span)
}

/// The symbol `name`.
fn symbol(name: Name, span: Span) -> SForm {
    Spanned::new(Form::Symbol(name), span)
}

/// The list of `items`.
fn list(items: Vec<SForm>, span: Span) -> SForm {
    Spanned::new(Form::List(items), span)
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/var_tests/mod.rs"]
mod tests;
