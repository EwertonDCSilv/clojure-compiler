//! Analysis of a top-level `extend-type` (ADR-0008, #1260).
//!
//! Each protocol method of the form becomes one implementation lambda,
//! registered at program start under every runtime dispatch key that the
//! extended class has ([`dispatch_keys`]): one key for a record, a `deftype`,
//! a built-in type or a host-object class, several for a JVM interface that
//! several native types implement (`clojure.lang.Named`,
//! `java.lang.CharSequence`, `java.util.Collection`, `clojure.lang.IDeref`
//! with its host classes too), and none for a JDK class
//! that no native value has (`java.lang.Short`, `java.time.Instant`, …). An
//! extension of such a class compiles to nothing, its bodies unanalyzed, since
//! no value can ever dispatch to it.
//!
//! A protocol without methods, a marker such as fipp's `IOverride` (#1346),
//! has a reserved method ID of its own; extending a class with it registers
//! `true` under that ID, which `satisfies?` then finds.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Dispatch, Function};
use crate::primitives::unsupported;
use crate::top_level::{core_capability_mid, key_for, MethodDecl, MethodImpls};
use clojure_diagnostics::Diagnostics;
use clojure_span::Span;
use clojure_syntax::{Form, SForm};

/// The `RegisterMethod` forms of `(extend-type typename impls...)` at
/// `span`, after the lambdas they make are pushed to the analyzer's
/// functions. An unknown method or class, or a method that fails to
/// analyze, adds its diagnostic to `diags` and registers nothing.
pub(crate) fn extend_type(
    an: &mut Analyzer<'_>,
    typename: &str,
    impls: MethodImpls,
    span: Span,
    diags: &mut Diagnostics,
) -> Vec<Ast> {
    let mut registrations = Vec::new();
    for (mname, decls) in impls {
        let Some(mid) = method_id(an, &mname) else {
            diags.push(unsupported(
                format!("método de protocolo desconhecido: {mname}"),
                span,
            ));
            continue;
        };
        let Some(keys) = dispatch_keys(typename, an) else {
            diags.push(unsupported(
                format!("tipo desconhecido em extend-type: {typename}"),
                span,
            ));
            continue;
        };
        if keys.is_empty() {
            continue;
        }
        match implementation(an, &decls, span) {
            Ok(make) => registrations.extend(keys.into_iter().map(|key| Ast::RegisterMethod {
                method_id: mid,
                key: Box::new(key),
                impl_fn: Box::new(make.clone()),
            })),
            Err(diagnostic) => diags.push(diagnostic),
        }
    }
    registrations
}

/// The `RegisterMethod` forms of top-level `(extend-type typename ...)` form
/// `form`: those of its method `impls` ([`extend_type`]) and of the marker
/// protocols it lists ([`extend_markers`]).
pub(crate) fn extend_form(
    an: &mut Analyzer<'_>,
    form: &SForm,
    typename: &str,
    impls: MethodImpls,
    diags: &mut Diagnostics,
) -> Vec<Ast> {
    let mut registrations = extend_type(an, typename, impls, form.span, diags);
    let protocols = extended_protocols(form);
    registrations.extend(extend_markers(an, typename, &protocols, form.span, diags));
    registrations
}

/// The `RegisterMethod` forms that mark `typename` as satisfying each marker
/// protocol among `protocols` (#1346): the value `true` under the marker's
/// reserved ID. A protocol with methods registers nothing here; an unknown
/// class adds its diagnostic to `diags`.
fn extend_markers(
    an: &Analyzer<'_>,
    typename: &str,
    protocols: &[String],
    span: Span,
    diags: &mut Diagnostics,
) -> Vec<Ast> {
    let markers: Vec<i64> = protocols.iter().filter_map(|p| marker_id(an, p)).collect();
    if markers.is_empty() {
        return Vec::new();
    }
    let Some(keys) = dispatch_keys(typename, an) else {
        diags.push(unsupported(
            format!("tipo desconhecido em extend-type: {typename}"),
            span,
        ));
        return Vec::new();
    };
    markers
        .iter()
        .flat_map(|&mid| {
            keys.iter().map(move |key| Ast::RegisterMethod {
                method_id: mid,
                key: Box::new(key.clone()),
                impl_fn: Box::new(Ast::Bool(true)),
            })
        })
        .collect()
}

/// The reserved method ID of `protocol` when it is a program protocol without
/// methods, a marker (#1346); `None` for any other name.
fn marker_id(an: &Analyzer<'_>, protocol: &str) -> Option<i64> {
    let &mid = an.protocols.get(protocol)?;
    (!an.protos.values().any(|&(method, _)| method == mid)).then_some(mid)
}

/// The protocol names that `(extend-type typename P (m ...) Q ...)` lists: the
/// symbols among its implementation items, unqualified.
fn extended_protocols(form: &SForm) -> Vec<String> {
    let Form::List(items) = form.node.strip_meta() else {
        return Vec::new();
    };
    items
        .iter()
        .skip(2)
        .filter_map(|item| match item.node.strip_meta() {
            Form::Symbol(name) => Some(name.name.clone()),
            _ => None,
        })
        .collect()
}

/// The runtime method ID of `mname`: a core capability's reserved negative
/// ID, else the program protocol method's.
///
/// ABI: core capabilities use reserved negative IDs outside the positive
/// program protocol-ID namespace (ADR-0008).
pub(crate) fn method_id(an: &Analyzer<'_>, mname: &str) -> Option<i64> {
    core_capability_mid(mname).or_else(|| an.protos.get(mname).map(|&(mid, _)| mid))
}

/// The dispatch keys of the extended class `typename`, as [`key_for`] gives
/// one, or every native type key of a JVM interface; an empty list for a JDK
/// class without native values, and `None` for an unknown class.
pub(crate) fn dispatch_keys(typename: &str, an: &Analyzer<'_>) -> Option<Vec<Ast>> {
    if let Some(key) = key_for(typename, an.records, an.deftypes) {
        return Some(vec![key]);
    }
    if let Some(codes) = crate::type_names::interface_codes(typename) {
        let classes = crate::type_names::interface_host_classes(typename)
            .iter()
            .map(|class| Ast::Symbol((*class).to_owned()));
        return Some(
            codes
                .iter()
                .map(|&code| Ast::Int(code))
                .chain(classes)
                .collect(),
        );
    }
    crate::type_names::without_native_values(typename).then(Vec::new)
}

/// Pushes the lambda of method `decls` to the analyzer's functions and
/// returns the form that makes it.
fn implementation(
    an: &mut Analyzer<'_>,
    decls: &[MethodDecl],
    span: Span,
) -> Result<Ast, clojure_diagnostics::Diagnostic> {
    let (methods, local_count, captures) = an.analyze_methods(decls, true, span)?;
    let lambda = format!("__impl_{}", an.lam);
    an.lam += 1;
    let arity = methods[0].params.len();
    an.functions.push(Function {
        name: lambda.clone(),
        methods,
        local_count,
        is_lambda: true,
        dispatch: Dispatch::None,
    });
    Ok(Ast::MakeFn {
        lambda,
        arity,
        captures,
    })
}

#[cfg(test)]
#[path = "../tests/unit/extend_type/mod.rs"]
mod tests;
