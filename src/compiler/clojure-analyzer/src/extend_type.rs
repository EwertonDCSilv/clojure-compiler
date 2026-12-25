//! Analysis of a top-level `extend-type` (ADR-0008, #1260).
//!
//! Each protocol method of the form becomes one implementation lambda,
//! registered at program start under every runtime dispatch key that the
//! extended class has ([`dispatch_keys`]): one key for a record, a `deftype`,
//! a built-in type or a host-object class, several for a JVM interface that
//! several native types implement (`clojure.lang.Named`,
//! `java.lang.CharSequence`, `java.util.Collection`), and none for a JDK class
//! that no native value has (`java.lang.Short`, `java.time.Instant`, …). An
//! extension of such a class compiles to nothing, its bodies unanalyzed, since
//! no value can ever dispatch to it.

use crate::analysis::Analyzer;
use crate::ast::{Ast, Dispatch, Function};
use crate::primitives::unsupported;
use crate::top_level::{core_capability_mid, key_for, MethodDecl, MethodImpls};
use clojure_diagnostics::Diagnostics;
use clojure_span::Span;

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
        return Some(codes.iter().map(|&code| Ast::Int(code)).collect());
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
