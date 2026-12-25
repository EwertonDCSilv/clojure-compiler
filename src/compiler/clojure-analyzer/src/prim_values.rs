//! Variadic primitives used as first-class values (issue #233).
//!
//! A primitive in call position lowers to an inline operation with the call's own
//! arity. As a value (`(apply + 1 [2 3])`, `(map str xs ys)`), a variadic primitive
//! stands for a fixed multi-arity function whose source is listed here: the
//! two-argument method calls the primitive directly, as the previous fixed-arity
//! wrapper did, and the other arities fold with `clojure.core/reduce` or loop over
//! the arguments, as on the JVM. Comparisons loop instead of applying themselves,
//! so no source refers to its own primitive as a value. The `print` family keeps
//! its E0100 diagnostic: its spacing and nil printing differ from `str`. A
//! fixed-arity primitive used as a value becomes a lambda calling it directly.
//!
//! INVARIANT: the sources name every primitive through `clojure.core/`. They
//! are analyzed in the namespace that uses the value, where a program may
//! define its own `list` or `+` (ADR-0028 G2, #982).

use crate::analysis::Analyzer;
use crate::ast::{Ast, Callee, Dispatch, FnMethod, Function, MethodOptimization, Prim};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The Clojure source of the function that stands for `prim` as a value, or
/// `None` when the primitive keeps its fixed-arity wrapper or has no value form.
pub(crate) fn variadic_value_source(prim: Prim) -> Option<&'static str> {
    Some(match prim {
        Prim::Add => "(clojure.core/fn ([] 0) ([a] (clojure.core/+ a)) ([a b] (clojure.core/+ a b)) ([a b & more] (clojure.core/reduce (clojure.core/fn [x y] (clojure.core/+ x y)) (clojure.core/+ a b) more)))",
        Prim::Mul => "(clojure.core/fn ([] 1) ([a] (clojure.core/* a)) ([a b] (clojure.core/* a b)) ([a b & more] (clojure.core/reduce (clojure.core/fn [x y] (clojure.core/* x y)) (clojure.core/* a b) more)))",
        Prim::Sub => "(clojure.core/fn ([a] (clojure.core/- a)) ([a b] (clojure.core/- a b)) ([a b & more] (clojure.core/reduce (clojure.core/fn [x y] (clojure.core/- x y)) (clojure.core/- a b) more)))",
        // The variadic arity appends to one StringBuilder, so `(apply str xs)`
        // is linear in the result length (#1104); its final string joins
        // surrogate halves that adjacent arguments split.
        Prim::Str => "(clojure.core/fn ([] \"\") ([a] (clojure.core/str a)) ([a b] (clojure.core/str a b)) ([a b & more] (clojure.core/let [sb (clojure.core/__cljn-sb-new 16)] (clojure.core/__cljn-sb-append sb (clojure.core/str a b)) (clojure.core/reduce (clojure.core/fn [_ y] (clojure.core/__cljn-sb-append sb (clojure.core/str y))) nil more) (clojure.core/__cljn-sb-to-string sb))))",
        Prim::Vector => "(clojure.core/fn [& xs] (clojure.core/vec xs))",
        Prim::List => "(clojure.core/fn [& xs] (if xs xs (clojure.core/list)))",
        // `(hash-map)` is an empty hash map, so every result is one (#1112).
        Prim::HashMap => "(clojure.core/fn [& kvs] (clojure.core/__cljn-assoc-pairs (clojure.core/hash-map) kvs))",
        Prim::HashSet => "(clojure.core/fn [& xs] (clojure.core/into #{} xs))",
        // A nil comparator is the natural order (#1103).
        Prim::SortedMap => "(clojure.core/fn [& kvs] (clojure.core/apply clojure.core/sorted-map-by nil kvs))",
        Prim::SortedSet => "(clojure.core/fn [& xs] (clojure.core/apply clojure.core/sorted-set-by nil xs))",
        Prim::Conj => "(clojure.core/fn ([] []) ([c] c) ([c x] (clojure.core/conj c x)) ([c x & xs] (clojure.core/reduce (clojure.core/fn [acc y] (clojure.core/conj acc y)) (clojure.core/conj c x) xs)))",
        // `(apply dissoc m ks)` in clj-commons.format.exceptions (#365).
        Prim::Dissoc => "(clojure.core/fn ([m] m) ([m k] (clojure.core/dissoc m k)) ([m k & ks] (clojure.core/reduce (clojure.core/fn [acc x] (clojure.core/dissoc acc x)) (clojure.core/dissoc m k) ks)))",
        Prim::Eq => "(clojure.core/fn ([a] true) ([a b] (clojure.core/= a b)) ([a b & more] (if (clojure.core/= a b) (clojure.core/every? (clojure.core/fn [x] (clojure.core/= a x)) more) false)))",
        Prim::Lt => "(clojure.core/fn ([a] true) ([a b] (clojure.core/< a b)) ([a b & more] (clojure.core/loop [x a y b r more] (if (clojure.core/< x y) (if r (recur y (clojure.core/first r) (clojure.core/next r)) true) false))))",
        Prim::Le => "(clojure.core/fn ([a] true) ([a b] (clojure.core/<= a b)) ([a b & more] (clojure.core/loop [x a y b r more] (if (clojure.core/<= x y) (if r (recur y (clojure.core/first r) (clojure.core/next r)) true) false))))",
        Prim::Gt => "(clojure.core/fn ([a] true) ([a b] (clojure.core/> a b)) ([a b & more] (clojure.core/loop [x a y b r more] (if (clojure.core/> x y) (if r (recur y (clojure.core/first r) (clojure.core/next r)) true) false))))",
        Prim::Ge => "(clojure.core/fn ([a] true) ([a b] (clojure.core/>= a b)) ([a b & more] (clojure.core/loop [x a y b r more] (if (clojure.core/>= x y) (if r (recur y (clojure.core/first r) (clojure.core/next r)) true) false))))",
        _ => return None,
    })
}

/// Whether a direct call of `prim` with `argc` arguments calls the variadic
/// value function (#644): only the chained comparisons `=`, `<`, `<=`, `>`
/// and `>=`, with one or three or more arguments. Two arguments stay the
/// inline primitive, and none keeps the arity diagnostic, as on the JVM.
fn calls_variadic_comparison(prim: Prim, argc: usize) -> bool {
    let comparison = matches!(prim, Prim::Eq | Prim::Lt | Prim::Le | Prim::Gt | Prim::Ge);
    comparison && argc != 0 && argc != 2
}

/// The form that `(conj args...)` stands for when `args` are not exactly a
/// collection and one item (#381), as on the JVM: `[]` without arguments, the
/// collection itself with one, and nested two-argument `conj` calls, left to
/// right, with several items.
pub(crate) fn conj_call_form(args: &[SForm], span: Span) -> SForm {
    let Some((coll, items)) = args.split_first() else {
        return Spanned::new(Form::Vector(Vec::new()), span);
    };
    let conj = Spanned::new(Form::Symbol(Name::qualified("clojure.core", "conj")), span);
    items.iter().fold(coll.clone(), |acc, item| {
        Spanned::new(Form::List(vec![conj.clone(), acc, item.clone()]), span)
    })
}

/// The form that a call of primitive `prim` with `args` stands for when the
/// primitive itself cannot take them, or `None` when it can: `conj` without
/// exactly a collection and one item (#381), and `hash-map` (#1102) or
/// `sorted-map` (#1103) with an odd number of arguments, which call
/// `array-map` and `sorted-map-by` so that the call compiles and throws the
/// JVM's IllegalArgumentException when it runs.
pub(crate) fn rewritten_call_form(prim: Prim, args: &[SForm], span: Span) -> Option<SForm> {
    match prim {
        Prim::Conj if args.len() != 2 => Some(conj_call_form(args, span)),
        Prim::HashMap if args.len() % 2 == 1 => Some(core_call("array-map", &[], args, span)),
        Prim::SortedMap if args.len() % 2 == 1 => {
            let natural = Spanned::new(Form::Nil, span);
            Some(core_call("sorted-map-by", &[natural], args, span))
        }
        _ => None,
    }
}

/// The call `(clojure.core/name lead... args...)` at `span`.
fn core_call(name: &str, lead: &[SForm], args: &[SForm], span: Span) -> SForm {
    let callee = Spanned::new(Form::Symbol(Name::qualified("clojure.core", name)), span);
    let items = std::iter::once(callee)
        .chain(lead.iter().cloned())
        .chain(args.iter().cloned());
    Spanned::new(Form::List(items.collect()), span)
}

/// Returns `form` with every node's span replaced by `span`, so diagnostics of
/// generated code point at the primitive's use site.
fn respan(form: SForm, span: Span) -> SForm {
    let node = match form.node {
        Form::List(items) => Form::List(items.into_iter().map(|f| respan(f, span)).collect()),
        Form::Vector(items) => Form::Vector(items.into_iter().map(|f| respan(f, span)).collect()),
        Form::Set(items) => Form::Set(items.into_iter().map(|f| respan(f, span)).collect()),
        Form::Map(pairs) => Form::Map(
            pairs
                .into_iter()
                .map(|(k, v)| (respan(k, span), respan(v, span)))
                .collect(),
        ),
        other => other,
    };
    Spanned::new(node, span)
}

impl Analyzer<'_> {
    /// Analyzes the value form of a variadic primitive used at `span`.
    ///
    /// # Errors
    ///
    /// Propagates analysis errors of the generated function, which the fixed
    /// sources above do not produce.
    pub(crate) fn analyze_prim_value(
        &mut self,
        source: &str,
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        // INVARIANT: every source in `variadic_value_source` is one valid form.
        let form = clojure_reader::read_all(span.source, source)
            .expect("generated primitive value source reads")
            .remove(0);
        self.analyze(&respan(form, span), false)
    }

    /// Lowers a direct comparison call (`=`, `<`, `<=`, `>`, `>=`) with one or
    /// three or more arguments to a call of the comparison's variadic value
    /// function (#644), so each argument is evaluated once, left to right, and
    /// the adjacent pairs are compared as on the JVM. Returns `None` for any
    /// other primitive, for two arguments (the inline primitive) and for none
    /// (the arity diagnostic).
    ///
    /// # Errors
    ///
    /// Propagates argument analysis failures.
    pub(crate) fn comparison_call(
        &mut self,
        prim: Prim,
        args: &[SForm],
        span: Span,
    ) -> Result<Option<Ast>, Diagnostic> {
        if !calls_variadic_comparison(prim, args.len()) {
            return Ok(None);
        }
        let Some(source) = variadic_value_source(prim) else {
            return Ok(None);
        };
        let f = self.analyze_prim_value(source, span)?;
        let args = self.analyze_seq(args)?;
        Ok(Some(Ast::CallValue {
            f: Box::new(f),
            args,
        }))
    }

    /// Returns a closure over a new lambda of `arity` parameters that calls the
    /// fixed-arity `prim` with them, registering the lambda as `__prim_<n>`.
    pub(crate) fn prim_value_lambda(&mut self, prim: Prim, arity: usize) -> Ast {
        let params: Vec<String> = (0..arity).map(|i| format!("__p{i}")).collect();
        let call_args = (0..arity).map(|i| Ast::Local(i as u32)).collect();
        let body = Ast::Call {
            callee: Callee::Prim(prim),
            args: call_args,
        };
        let lname = format!("__prim_{}", self.lam);
        self.lam += 1;
        self.functions.push(Function {
            name: lname.clone(),
            methods: vec![FnMethod {
                params,
                rest: None,
                body,
                optimization: MethodOptimization::default(),
            }],
            local_count: arity as u32,
            is_lambda: true,
            dispatch: Dispatch::None,
        });
        Ast::MakeFn {
            lambda: lname,
            arity,
            captures: vec![],
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/prim_values/mod.rs"]
mod tests;
