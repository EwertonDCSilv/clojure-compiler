//! `extend` with method maps computed at run time (#1274).
//!
//! A top-level `extend` with literal maps is rewritten before analysis
//! ([`crate::extend_maps`]). Any other `(extend Type P impls ...)`, such as
//! loom's `(extend T Graph (merge default-all default-unweighted))` or an
//! `extend` inside a function, registers its methods when it runs, as the
//! JVM's `extend` does. Each map is evaluated once, and every method of `P`
//! is registered for `Type` with a function that looks the method up in the
//! map at each call:
//!
//! ```text
//! (let [__cljn-extend-impls-0 impls]
//!   (__cljn-extend! Type m
//!     (fn ([a0] ((clojure.core/__cljn-extend-fn __cljn-extend-impls-0 :m "ns/P" a0) a0))))
//!   ...
//!   nil)
//! ```
//!
//! A method the map lacks throws the JVM's IllegalArgumentException `No
//! implementation of method: :m of protocol: #'ns/P found for class: C`
//! when called. Unlike the JVM, `Type` also satisfies `P` for the methods its
//! map lacks, and an `extend` that never runs still names a known protocol.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The pseudo-form that registers one method implementation for a type.
const REGISTER: &str = "__cljn-extend!";

/// The pseudo-form that registers one method implementation for a dispatch
/// key computed at run time (#1355).
const REGISTER_KEY: &str = "__cljn-extend-key!";

/// The local holding a computed `extend` type.
const COMPUTED_TYPE: &str = "__cljn-extend-type";

/// The local holding the dispatch keys of a computed `extend` type.
const COMPUTED_KEYS: &str = "__cljn-extend-keys";

/// Whether `head` is a run-time registration form that
/// [`Analyzer::register`] analyzes: `defmethod`, `extend`, [`REGISTER`] or
/// [`REGISTER_KEY`].
pub(crate) fn is_registration(head: &str) -> bool {
    matches!(head, "defmethod" | "extend" | REGISTER | REGISTER_KEY)
}

impl Analyzer<'_> {
    /// Analyzes the run-time registration form `head` (see
    /// [`is_registration`]) with its `args`.
    ///
    /// # Errors
    ///
    /// As the analysis of that form.
    pub(crate) fn register(
        &mut self,
        head: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        match head {
            "defmethod" => self.analyze_lexical_defmethod(args, span),
            "extend" => self.analyze_lexical_extend(args, span),
            REGISTER_KEY => self.analyze_keyed_registration(args, span),
            _ => self.analyze_register_extension(args, span),
        }
    }

    /// Analyzes `(extend Type P impls ...)` (`args` after `extend`) as the
    /// run-time registration of its methods, returning nil.
    ///
    /// # Errors
    ///
    /// E0100 for an odd or empty protocol list, an unknown protocol, or a
    /// method that cannot be registered.
    pub(crate) fn analyze_lexical_extend(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let Some((target, pairs)) = args.split_first() else {
            return Err(unsupported("extend requer um tipo", span));
        };
        if pairs.is_empty() || pairs.len() % 2 != 0 {
            return Err(unsupported("extend requer pares de protocolo e mapa", span));
        }
        let build = Builder { span };
        let mut bindings = Vec::new();
        let mut body = Vec::new();
        // A computed type registers for the keys of its class value (#1355).
        let target = if crate::computed_extend::is_computed(target) {
            let table = crate::computed_extend::class_keys_table(self, span);
            bindings.extend([build.symbol(COMPUTED_TYPE), target.clone()]);
            let lookup = build.list(vec![
                clojure_expand::core_symbol("get", span),
                table,
                build.symbol(COMPUTED_TYPE),
                build.node(Form::Vector(vec![build.symbol(COMPUTED_TYPE)])),
            ]);
            bindings.extend([build.symbol(COMPUTED_KEYS), lookup]);
            None
        } else {
            Some(target)
        };
        for (index, pair) in pairs.chunks_exact(2).enumerate() {
            let impls = format!("__cljn-extend-impls-{index}");
            let methods = self.protocol_methods(&pair[0])?;
            let protocol = self.protocol_label(&pair[0]);
            bindings.extend([build.symbol(&impls), pair[1].clone()]);
            body.extend(methods.into_iter().map(|(method, arities)| {
                let lookup = Lookup {
                    impls: &impls,
                    method: &method,
                    protocol: &protocol,
                };
                let function = build.method_function(&lookup, &arities);
                match target {
                    Some(target) => build.registration(target, lookup.method, function),
                    None => build.keyed_registration(lookup.method, function),
                }
            }));
        }
        body.push(build.node(Form::Nil));
        self.analyze(&build.let_form(bindings, body), false)
    }

    /// Analyzes `(__cljn-extend! Type m impl)`: the registration
    /// of function `impl` as method `m` for every dispatch key of `Type`.
    ///
    /// # Errors
    ///
    /// E0100 for a malformed form, an unknown method or type, and analysis
    /// errors of `impl`.
    pub(crate) fn analyze_register_extension(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [target, method, impl_fn] = args else {
            return Err(unsupported("registro de extend malformado", span));
        };
        let (Some(typename), Form::Symbol(method)) = (type_name(target), &method.node) else {
            return Err(unsupported("registro de extend malformado", span));
        };
        let mid = crate::extend_type::method_id(self, &method.name).ok_or_else(|| {
            unsupported(
                format!("método de protocolo desconhecido: {}", method.name),
                span,
            )
        })?;
        let keys = crate::extend_type::dispatch_keys(&typename, self)
            .ok_or_else(|| unsupported(format!("tipo desconhecido em extend: {typename}"), span))?;
        let make = self.analyze(impl_fn, false)?;
        let mut registrations: Vec<Ast> = keys
            .into_iter()
            .map(|key| Ast::RegisterMethod {
                method_id: mid,
                key: Box::new(key),
                impl_fn: Box::new(make.clone()),
            })
            .collect();
        registrations.push(Ast::Nil);
        Ok(Ast::Do(registrations))
    }

    /// Analyzes `(__cljn-extend-key! key m impl)`: the registration of
    /// function `impl` as method `m` for the dispatch key `key` evaluates to.
    ///
    /// # Errors
    ///
    /// E0100 for a malformed form or an unknown method, and analysis errors of
    /// `key` and `impl`.
    fn analyze_keyed_registration(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Ast, Diagnostic> {
        let [key, method, impl_fn] = args else {
            return Err(unsupported("registro de extend malformado", span));
        };
        let Form::Symbol(method) = &method.node else {
            return Err(unsupported("registro de extend malformado", span));
        };
        let mid = crate::extend_type::method_id(self, &method.name).ok_or_else(|| {
            unsupported(
                format!("método de protocolo desconhecido: {}", method.name),
                span,
            )
        })?;
        Ok(Ast::Do(vec![
            Ast::RegisterMethod {
                method_id: mid,
                key: Box::new(self.analyze(key, false)?),
                impl_fn: Box::new(self.analyze(impl_fn, false)?),
            },
            Ast::Nil,
        ]))
    }

    /// The methods of the program protocol `protocol` names, each with its
    /// declared arities, in method-ID order.
    fn protocol_methods(&self, protocol: &SForm) -> Result<Vec<(String, Vec<usize>)>, Diagnostic> {
        let unknown = || {
            unsupported(
                format!("protocolo desconhecido em extend: {}", protocol.node),
                protocol.span,
            )
        };
        let Form::Symbol(name) = protocol.node.strip_meta() else {
            return Err(unknown());
        };
        let short = name.name.rsplit('.').next().unwrap_or(&name.name);
        let &first = self.protocols.get(short).ok_or_else(unknown)?;
        let mut methods: Vec<(i64, String, Vec<usize>)> = self
            .protos
            .iter()
            .filter(|&(_, &(mid, _))| {
                crate::protocol_interop::declares_method(self.protocols, first, mid)
            })
            .map(|(method, &(mid, _))| {
                let arities = self
                    .sigs
                    .get(method)
                    .map_or_else(Vec::new, |sigs| sigs.iter().map(|&(n, _)| n).collect());
                (mid, method.clone(), arities)
            })
            .collect();
        methods.sort();
        Ok(methods
            .into_iter()
            .map(|(_, method, arities)| (method, arities))
            .collect())
    }

    /// `ns/P` for protocol symbol `protocol`, as the JVM prints its Var:
    /// an alias resolved, an unqualified name in the current namespace.
    fn protocol_label(&self, protocol: &SForm) -> String {
        let Form::Symbol(name) = protocol.node.strip_meta() else {
            return protocol.node.to_string();
        };
        let ns = match name.ns.as_deref() {
            Some(alias) => self
                .aliases
                .get(&self.cur_ns)
                .and_then(|aliases| aliases.get(alias))
                .map_or(alias, String::as_str),
            None => &self.cur_ns,
        };
        format!("{ns}/{}", name.name)
    }
}

/// The type name `target` gives `extend`: a symbol's text, or `nil`.
fn type_name(target: &SForm) -> Option<String> {
    match target.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() => Some(name.name.clone()),
        Form::Nil => Some("nil".to_string()),
        _ => None,
    }
}

/// The method lookup one registered function makes.
struct Lookup<'l> {
    /// The local holding the method map.
    impls: &'l str,
    /// The method name.
    method: &'l str,
    /// The protocol, `ns/P`.
    protocol: &'l str,
}

/// Builds the forms of one `extend` at its span.
struct Builder {
    span: Span,
}

impl Builder {
    fn node(&self, form: Form) -> SForm {
        Spanned::new(form, self.span)
    }

    fn symbol(&self, name: &str) -> SForm {
        self.node(Form::Symbol(Name::simple(name)))
    }

    fn list(&self, items: Vec<SForm>) -> SForm {
        self.node(Form::List(items))
    }

    /// `(let [bindings] body...)`.
    fn let_form(&self, bindings: Vec<SForm>, body: Vec<SForm>) -> SForm {
        let mut items = vec![
            clojure_expand::core_symbol("let", self.span),
            self.node(Form::Vector(bindings)),
        ];
        items.extend(body);
        self.list(items)
    }

    /// `(__cljn-extend! target m function)`.
    fn registration(&self, target: &SForm, method: &str, function: SForm) -> SForm {
        self.list(vec![
            self.symbol(REGISTER),
            target.clone(),
            self.symbol(method),
            function,
        ])
    }

    /// The registration of `function` as method `m` for each key of
    /// [`COMPUTED_KEYS`]: `(let [f function] (reduce (fn [_ k]
    /// (__cljn-extend-key! k m f)) nil keys))`, so `function` is made once.
    fn keyed_registration(&self, method: &str, function: SForm) -> SForm {
        let (implementation, key) = ("__cljn-extend-impl", "__cljn-extend-key");
        let step = self.list(vec![
            clojure_expand::core_symbol("fn", self.span),
            self.node(Form::Vector(vec![self.symbol("_"), self.symbol(key)])),
            self.list(vec![
                self.symbol(REGISTER_KEY),
                self.symbol(key),
                self.symbol(method),
                self.symbol(implementation),
            ]),
        ]);
        let registrations = self.list(vec![
            clojure_expand::core_symbol("reduce", self.span),
            step,
            self.node(Form::Nil),
            self.symbol(COMPUTED_KEYS),
        ]);
        self.let_form(
            vec![self.symbol(implementation), function],
            vec![registrations],
        )
    }

    /// `(fn ([a0 ...] (lookup a0 ...)) ...)`: the function registered for a
    /// method, which calls the implementation its map holds.
    fn method_function(&self, lookup: &Lookup<'_>, arities: &[usize]) -> SForm {
        let mut function = vec![clojure_expand::core_symbol("fn", self.span)];
        for &arity in arities {
            let params: Vec<SForm> = (0..arity).map(|i| self.symbol(&format!("a{i}"))).collect();
            let Some(receiver) = params.first().cloned() else {
                continue;
            };
            let found = self.list(vec![
                clojure_expand::core_symbol("__cljn-extend-fn", self.span),
                self.symbol(lookup.impls),
                self.node(Form::Keyword(Name::simple(lookup.method))),
                self.node(Form::Str(lookup.protocol.to_string())),
                receiver,
            ]);
            let call = std::iter::once(found)
                .chain(params.iter().cloned())
                .collect();
            function.push(self.list(vec![self.node(Form::Vector(params)), self.list(call)]));
        }
        self.list(function)
    }
}

#[cfg(test)]
#[path = "../tests/unit/lexical_extend/mod.rs"]
mod tests;
