//! Top-level form recognition: `def`, `defn`, `defrecord`, `defprotocol`,
//! `extend-type`, `defmulti`, and `defmethod`, plus the `analyze`/
//! `analyze_expanded` entry points that drive per-form analysis.

use crate::analysis::*;
use crate::ast::*;
use crate::core_names::names_form;
use crate::optimizations::*;
use crate::primitives::*;
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_syntax::{Form, SForm};
use std::collections::HashMap;

/// Expands and analyzes top-level forms into a compilable program.
///
/// Analysis is deterministic for a fixed form sequence. It collects top-level
/// signatures before analyzing bodies, allowing forward references between
/// functions.
///
/// # Errors
///
/// Returns all diagnostics collected while analyzing independent top-level
/// forms. No partial [`Program`] is returned when any error is present.
pub fn analyze(forms: &[SForm]) -> Result<Program, Diagnostics> {
    analyze_with(forms, &AnalyzeOptions::default())
}

/// Build options that change how the analyzer lowers source forms.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AnalyzeOptions {
    /// `build --jvm-interop` (ADR-0024, #459). When set, interop with classes
    /// or members outside the host-class registry lowers to the generic JVM
    /// bridge (see `jvm_interop`) instead of E0140/E0141.
    pub jvm_interop: bool,
}

/// [`analyze`] with explicit build `options`.
///
/// # Errors
///
/// As [`analyze`].
pub fn analyze_with(forms: &[SForm], options: &AnalyzeOptions) -> Result<Program, Diagnostics> {
    let expanded = crate::expand_all(forms);
    let expanded = crate::go_blocks::rewrite_program(&expanded)?;
    analyze_expanded(&expanded, options)
}

/// Analyzes a macro-expanded program. Inline record and protocol-interface forms
/// are expanded first and a var table is added when needed. A first pass collects
/// namespaces, signatures, protocols, records, multimethods and globals; the
/// second analyzes each form. Every error is collected as a diagnostic.
pub(crate) fn analyze_expanded(
    forms: &[SForm],
    options: &AnalyzeOptions,
) -> Result<Program, Diagnostics> {
    let mut diags = Diagnostics::new();
    // Inline record methods become extend-type forms (#303) and records get their
    // map factories (#313); resolve/find-ns use a synthesized var table (#266, #281).
    // Protocol-interface targets expand before the inline split erases which
    // records implement a protocol inline (#416).
    // `deftype` lowers first, to host-object constructors and extend-type (#433).
    let (lowered, deftypes) = crate::deftypes::lower(forms);
    let interfaces = crate::protocol_interfaces::expand_interface_targets(&lowered);
    let mut split =
        crate::records::with_map_factories(crate::records::split_inline_impls(&interfaces));
    crate::compiler_control::strip_reflection_controls(&mut split, &mut diags);
    crate::defonce::normalize(&mut split, &mut diags);
    let extra = crate::reflection::table_forms(&split);
    let with_table: Vec<SForm> = split.into_iter().chain(extra).collect();
    let forms = &with_table[..];

    // Pass 1 collects top-level signatures so forward calls have arity data.
    let mut sigs: HashMap<String, Vec<(usize, bool)>> = HashMap::new();
    // Protocol methods map to (runtime method ID, arity); record names form the
    // user-defined dispatch-key set.
    let mut protos: HashMap<String, (i64, usize)> = HashMap::new();
    // Protocol name -> its first method id, for `satisfies?` (#290).
    let mut protocols: HashMap<String, i64> = HashMap::new();
    let mut records: std::collections::HashSet<String> = std::collections::HashSet::new();
    // Field names declared by any record, for `(.field r)` reads (#391).
    let mut record_fields: std::collections::HashSet<String> = std::collections::HashSet::new();
    // Multimethod names share the positive runtime method-ID namespace.
    let mut multis: HashMap<String, i64> = HashMap::new();
    // Top-level `def` globals: mangled name -> permanent-root index, source order.
    let mut globals: HashMap<String, u32> = HashMap::new();
    // Per-namespace alias -> target-namespace, for qualified reference resolution.
    let mut aliases: HashMap<String, HashMap<String, String>> = HashMap::new();
    // Per-namespace `:refer`/`:use` names, for unqualified resolution (#244).
    let mut refers: HashMap<String, crate::refers::NamespaceRefers> = HashMap::new();
    // Current namespace while walking forms; `def`/`defn` names are mangled by it.
    let mut cur_ns = String::from("user");
    let mut next_mid: i64 = 1;
    for f in forms {
        if let Some(ns) = form_ns(f) {
            let entry = aliases.entry(ns.clone()).or_default();
            for (alias, target) in form_aliases(f) {
                entry.insert(alias, target);
            }
            refers.insert(ns.clone(), crate::refers::form_refers(f));
            cur_ns = ns;
            continue;
        }
        if let Some((name, _)) = match_def(f) {
            let sym = mangle(&cur_ns, &name);
            if globals.contains_key(&sym) {
                diags.push(
                    Diagnostic::error("E0113", format!("redefinição de def não suportada: {name}"))
                        .with_span(f.span),
                );
            } else {
                let idx = globals.len() as u32;
                globals.insert(sym, idx);
            }
        } else if let Some((name, decls)) = match_defn(f) {
            sigs.insert(
                mangle(&cur_ns, &name),
                decls
                    .iter()
                    .map(|(p, r, _)| (p.len(), r.is_some()))
                    .collect(),
            );
        } else if let Some((name, fields)) = match_defrecord(f) {
            records.insert(name.clone());
            record_fields.extend(fields.iter().cloned());
            sigs.insert(format!("->{name}"), vec![(fields.len(), false)]);
        } else if let Some((pname, methods)) = match_defprotocol(f) {
            if !methods.is_empty() {
                protocols.insert(pname, next_mid);
            }
            for (mname, arities) in methods {
                protos.insert(mname.clone(), (next_mid, arities[0]));
                sigs.insert(mname, arities.iter().map(|&a| (a, false)).collect());
                next_mid += 1;
            }
        } else if let Some((name, _df)) = match_defmulti(f) {
            multis.insert(name.clone(), next_mid);
            sigs.insert(name, vec![(0, true)]); // variádico: encaminha qualquer aridade
            next_mid += 1;
        }
    }

    let mut an = Analyzer {
        sigs: &sigs,
        protos: &protos,
        protocols: &protocols,
        records: &records,
        deftypes: &deftypes,
        record_fields: &record_fields,
        globals: &globals,
        aliases: &aliases,
        refers: &refers,
        cur_ns: String::from("user"),
        frames: Vec::new(),
        functions: Vec::new(),
        lam: 0,
        jvm_interop: options.jvm_interop,
    };
    let mut main_body = Vec::new();

    // The synthetic main frame remains at the bottom while function frames are
    // pushed and popped above it.
    an.frames.push(Frame::new(false));

    for f in forms {
        if let Some(ns) = form_ns(f) {
            an.cur_ns = ns; // subsequent def/defn names are mangled by this namespace
            continue;
        }
        if let Some((name, value_form)) = match_def(f) {
            let index = an.globals[&mangle(&an.cur_ns, &name)];
            match an.analyze(&value_form, false) {
                Ok(value) => main_body.push(Ast::DefGlobal {
                    index,
                    value: Box::new(value),
                }),
                Err(d) => diags.push(d),
            }
        } else if let Some((name, decls)) = match_defn(f) {
            let sym = mangle(&an.cur_ns, &name);
            match an.analyze_methods(&decls, false, f.span) {
                Ok((methods, lc, _caps)) => an.functions.push(Function {
                    name: sym,
                    methods,
                    local_count: lc,
                    is_lambda: false,
                    dispatch: Dispatch::None,
                }),
                Err(d) => diags.push(d),
            }
        } else if let Some((rname, fields)) = match_defrecord(f) {
            // Synthesize ->Name as an ordinary function constructing the record.
            let make = Ast::MakeRecord {
                type_name: rname.clone(),
                fields: fields
                    .iter()
                    .enumerate()
                    .map(|(i, fld)| (fld.clone(), Ast::Local(i as u32)))
                    .collect(),
            };
            an.functions.push(Function {
                name: format!("->{rname}"),
                methods: vec![FnMethod {
                    params: fields.clone(),
                    rest: None,
                    body: make,
                    optimization: MethodOptimization::default(),
                }],
                local_count: fields.len() as u32,
                is_lambda: false,
                dispatch: Dispatch::None,
            });
        } else if let Some((_pname, methods)) = match_defprotocol(f) {
            // Each protocol method becomes a body-less dispatch stub.
            for (mname, _arities) in methods {
                let mid = an.protos[&mname].0;
                an.functions.push(Function {
                    name: mname,
                    methods: vec![],
                    local_count: 0,
                    is_lambda: false,
                    dispatch: Dispatch::Protocol(mid),
                });
            }
        } else if let Some((typename, impls)) = match_extend_type(f) {
            for (mname, decls) in impls {
                // ABI: core capabilities use reserved negative IDs outside the
                // positive program protocol-ID namespace (ADR-0008).
                let mid = match core_capability_mid(&mname) {
                    Some(cid) => cid,
                    None => {
                        let Some(&(mid, _)) = an.protos.get(&mname) else {
                            diags.push(unsupported(
                                format!("método de protocolo desconhecido: {mname}"),
                                f.span,
                            ));
                            continue;
                        };
                        mid
                    }
                };
                let Some(key) = key_for(&typename, an.records, an.deftypes) else {
                    diags.push(unsupported(
                        format!("tipo desconhecido em extend-type: {typename}"),
                        f.span,
                    ));
                    continue;
                };
                match an.analyze_methods(&decls, true, f.span) {
                    Ok((lmethods, lc, caps)) => {
                        let lname = format!("__impl_{}", an.lam);
                        an.lam += 1;
                        let arity = lmethods[0].params.len();
                        an.functions.push(Function {
                            name: lname.clone(),
                            methods: lmethods,
                            local_count: lc,
                            is_lambda: true,
                            dispatch: Dispatch::None,
                        });
                        let make = Ast::MakeFn {
                            lambda: lname,
                            arity,
                            captures: caps,
                        };
                        main_body.push(Ast::RegisterMethod {
                            method_id: mid,
                            key: Box::new(key),
                            impl_fn: Box::new(make),
                        });
                    }
                    Err(d) => diags.push(d),
                }
            }
        } else if let Some((name, df_form)) = match_defmulti(f) {
            let mid = multis[&name];
            // The top-level symbol is a multimethod dispatch stub.
            an.functions.push(Function {
                name,
                methods: vec![],
                local_count: 0,
                is_lambda: false,
                dispatch: Dispatch::Multi(mid),
            });
            // Register the dispatch function during program initialization.
            match an.analyze(&df_form, false) {
                Ok(df) => main_body.push(Ast::RegisterMulti {
                    method_id: mid,
                    dispatch_fn: Box::new(df),
                }),
                Err(d) => diags.push(d),
            }
        } else if let Some((name, dv_form, params, body_forms)) = match_defmethod(f) {
            let Some(&mid) = multis.get(&name) else {
                diags.push(unsupported(
                    format!("defmethod para multimethod desconhecido: {name}"),
                    f.span,
                ));
                continue;
            };
            let key = match an.analyze(&dv_form, false) {
                Ok(k) => k,
                Err(d) => {
                    diags.push(d);
                    continue;
                }
            };
            let decls = vec![(params, None, body_forms)];
            match an.analyze_methods(&decls, true, f.span) {
                Ok((lmethods, lc, caps)) => {
                    let lname = format!("__method_{}", an.lam);
                    an.lam += 1;
                    let arity = lmethods[0].params.len();
                    an.functions.push(Function {
                        name: lname.clone(),
                        methods: lmethods,
                        local_count: lc,
                        is_lambda: true,
                        dispatch: Dispatch::None,
                    });
                    let make = Ast::MakeFn {
                        lambda: lname,
                        arity,
                        captures: caps,
                    };
                    main_body.push(Ast::RegisterMethod {
                        method_id: mid,
                        key: Box::new(key),
                        impl_fn: Box::new(make),
                    });
                }
                Err(d) => diags.push(d),
            }
        } else {
            match an.analyze(f, false) {
                Ok(a) => main_body.push(a),
                Err(d) => diags.push(d),
            }
        }
    }

    let main_frame = an.frames.pop().unwrap();
    if diags.has_errors() {
        return Err(diags);
    }
    let mut functions = an.functions;
    optimize_transients(&mut functions, &mut main_body); // ADR-0009/0010.
    Ok(Program {
        functions,
        main_body,
        main_local_count: main_frame.max_slots,
        global_count: globals.len() as u32,
    })
}

/// One `defn` arity: its fixed parameter names, its rest parameter and its body.
pub(crate) type MethodDecl = (Vec<String>, Option<String>, Vec<SForm>);

/// The implementations of one `extend-type`: each method name with its arities.
pub(crate) type MethodImpls = Vec<(String, Vec<MethodDecl>)>;

/// A `defprotocol` name with each method's name and signature arities.
pub(crate) type ProtocolMethods = (String, Vec<(String, Vec<usize>)>);

/// Recognizes single- and multi-arity `defn` and returns its declarations.
pub(crate) fn match_defn(f: &SForm) -> Option<(String, Vec<MethodDecl>)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let head = items.first()?;
    let Form::Symbol(n) = head.node.strip_meta() else {
        return None;
    };
    if !(names_form(n, "defn") || names_form(n, "defn-")) {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    // Docstrings and attribute maps affect documentation and metadata, not the
    // compiled methods: skip `doc? attr-map?` and a trailing multi-arity attr-map.
    let mut rest = &items[2..];
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        rest = &rest[1..];
    }
    // Only multi-arity forms (methods as lists) take a trailing attribute map; a
    // single-arity body may legitimately end with a map literal.
    let multi_arity = matches!(
        rest.first().map(|f| f.node.strip_meta()),
        Some(Form::List(_))
    );
    if multi_arity && matches!(rest.last().map(|f| f.node.strip_meta()), Some(Form::Map(_))) {
        rest = &rest[..rest.len() - 1];
    }
    let methods = parse_methods(rest)?;
    Some((name, methods))
}

/// Mangles a namespace-qualified top-level name into a unique linker symbol, e.g.
/// `cljn.http.request` + `valid?` -> `cljn_http_request__valid?` (ADR-0013). Dots
/// become underscores; the `__` separator keeps names from distinct namespaces
/// disjoint. `def`/`defn` names are namespaced; protocol/multimethod/record names
/// stay global (project-wide unique) in the current P1 subset.
pub(crate) fn mangle(ns: &str, name: &str) -> String {
    format!("{}__{}", ns.replace('.', "_"), name)
}

/// The namespace name declared by a `(ns name ...)` form, if this form is one.
pub(crate) fn form_ns(f: &SForm) -> Option<String> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let Some(Form::Symbol(h)) = items.first().map(|x| x.node.strip_meta()) else {
        return None;
    };
    if !names_form(h, "ns") {
        return None;
    }
    match items.get(1).map(|x| x.node.strip_meta()) {
        Some(Form::Symbol(n)) => Some(n.to_string()),
        _ => None,
    }
}

/// The `alias -> target-namespace` pairs from a `(ns ... (:require [t :as a]))`
/// form. Bare `(:require t)` specs contribute `t -> t` so `t/name` also resolves.
pub(crate) fn form_aliases(f: &SForm) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Form::List(items) = f.node.strip_meta() else {
        return out;
    };
    for clause in items.iter().skip(2) {
        let Form::List(citems) = clause.node.strip_meta() else {
            continue;
        };
        let is_require = matches!(
            citems.first().map(|x| x.node.strip_meta()),
            Some(Form::Keyword(k)) if k.ns.is_none() && k.name == "require"
        );
        if !is_require {
            continue;
        }
        for spec in citems.iter().skip(1) {
            match spec.node.strip_meta() {
                Form::Vector(v) => {
                    let Some(Form::Symbol(target)) = v.first().map(|x| x.node.strip_meta()) else {
                        continue;
                    };
                    let target = target.to_string();
                    // Look for `:as alias`.
                    let mut alias = target.clone();
                    let mut i = 1;
                    while i + 1 < v.len() {
                        if matches!(v[i].node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == "as")
                        {
                            if let Form::Symbol(a) = v[i + 1].node.strip_meta() {
                                alias = a.to_string();
                            }
                        }
                        i += 1;
                    }
                    out.push((alias, target));
                }
                Form::Symbol(t) => {
                    let t = t.to_string();
                    out.push((t.clone(), t));
                }
                _ => {}
            }
        }
    }
    out
}

/// Full keyword text including any namespace, e.g. `cljn.error/domain`. The
/// runtime stores keywords as interned strings, so a namespaced keyword is simply
/// one whose name contains a slash.
pub(crate) fn keyword_text(n: &clojure_syntax::Name) -> String {
    match &n.ns {
        Some(ns) => format!("{ns}/{}", n.name),
        None => n.name.clone(),
    }
}

/// Recognizes `(def name value)` (top-level data). Returns the name and the
/// initializer form. A docstring between name and value is ignored.
pub(crate) fn match_def(f: &SForm) -> Option<(String, SForm)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let head = items.first()?;
    let Form::Symbol(n) = head.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "def") {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    let mut rest = &items[2..];
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..]; // skip docstring
    }
    let value = rest.first()?.clone();
    Some((name, value))
}

/// Recognizes `(defrecord Name [fields...])`.
///
/// Inline protocol implementations are not accepted approximately; remaining
/// forms are left for the analyzer to diagnose.
pub(crate) fn match_defrecord(f: &SForm) -> Option<(String, Vec<String>)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let head = items.first()?;
    let Form::Symbol(n) = head.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "defrecord") {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    let (fields, rest) = parse_params(items.get(2)?)?;
    if rest.is_some() {
        return None;
    }
    Some((name, fields))
}

/// Extracts a protocol name and `(method, arity)` declarations.
pub(crate) fn match_defprotocol(f: &SForm) -> Option<ProtocolMethods> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(n) = items.first()?.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "defprotocol") {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    let mut methods = Vec::new();
    for m in &items[2..] {
        if let Some(signature) = protocol_signature(m) {
            methods.push(signature);
        }
        // Protocol docstrings and other non-method forms do not affect dispatch.
    }
    Some((name, methods))
}

/// A `defprotocol` method `(name [params]... "doc"?)` as its name and the
/// parameter counts of its signatures (several arities, #364), or `None` for
/// other forms.
fn protocol_signature(m: &SForm) -> Option<(String, Vec<usize>)> {
    let Form::List(mi) = m.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(mn) = mi.first()?.node.strip_meta() else {
        return None;
    };
    let arities: Vec<usize> = mi[1..]
        .iter()
        .filter_map(|p| match p.node.strip_meta() {
            Form::Vector(ps) => Some(ps.len()),
            _ => None,
        })
        .collect();
    (!arities.is_empty()).then(|| (mn.name.clone(), arities))
}

/// Extracts an `extend-type` target and its method implementations.
///
/// Interleaved protocol names are ignored because current dispatch identity is
/// the method name. A method has one arity `(m [params] body...)` or several
/// `(m ([params] body...) ...)`; repeated entries for the same method, as inline
/// record methods write them, join into one multi-arity implementation (#364).
/// Rest parameters are rejected, as protocols do not allow them.
pub(crate) fn match_extend_type(f: &SForm) -> Option<(String, MethodImpls)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(n) = items.first()?.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "extend-type") {
        return None;
    }
    let typename = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(t)) if t.ns.is_none() => t.name.clone(),
        Some(Form::Nil) => "nil".to_string(),
        _ => return None,
    };
    let mut impls: MethodImpls = Vec::new();
    for it in &items[2..] {
        // A protocol-name symbol does not define a method and is ignored.
        let Form::List(mi) = it.node.strip_meta() else {
            continue;
        };
        let Some(Form::Symbol(mn)) = mi.first().map(|x| x.node.strip_meta()) else {
            continue;
        };
        let decls = parse_methods(&mi[1..])?;
        if decls.iter().any(|(_, rest, _)| rest.is_some()) {
            return None;
        }
        match impls.iter_mut().find(|(name, _)| *name == mn.name) {
            Some((_, existing)) => existing.extend(decls),
            None => impls.push((mn.name.clone(), decls)),
        }
    }
    Some((typename, impls))
}

/// Extracts a multimethod name and dispatch-function form, skipping an optional
/// docstring and attribute map.
pub(crate) fn match_defmulti(f: &SForm) -> Option<(String, SForm)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(n) = items.first()?.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "defmulti") {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    // `(defmulti name docstring? attr-map? dispatch-fn & options)`: a string or
    // map followed by more forms is documentation, not the dispatch function.
    let mut rest = items.get(2..)?;
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        rest = &rest[1..];
    }
    Some((name, rest.first()?.clone()))
}

/// Extracts a method name, dispatch value, parameters, and body from `defmethod`.
pub(crate) fn match_defmethod(f: &SForm) -> Option<(String, SForm, Vec<String>, Vec<SForm>)> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let Form::Symbol(n) = items.first()?.node.strip_meta() else {
        return None;
    };
    if !names_form(n, "defmethod") {
        return None;
    }
    let name = match items.get(1).map(|f| f.node.strip_meta()) {
        Some(Form::Symbol(nm)) if nm.ns.is_none() => nm.name.clone(),
        _ => return None,
    };
    let dispatch_val = items.get(2)?.clone();
    let (params, rest) = parse_params(items.get(3)?)?;
    if rest.is_some() {
        return None;
    }
    Some((name, dispatch_val, params, items[4..].to_vec()))
}

/// Maps core capability names to reserved negative method IDs.
///
/// ABI: values must match `CORE_ASSOC_ONE`, `CORE_NTH`, `CORE_NTH_OR`, and
/// `CORE_RECORD_TO_STRING` in the C runtime. Program protocols use separate IDs.
pub(crate) fn core_capability_mid(mname: &str) -> Option<i64> {
    match mname {
        "-assoc" => Some(-1),
        "-nth" => Some(-2),
        "-nth-not-found" => Some(-3),
        crate::records::TO_STRING_METHOD => Some(-4),
        _ => None,
    }
}

/// Builds the runtime dispatch key for a declared type name: a record (short or
/// fully qualified name), a built-in type (`type_names::dispatch_code`) or a
/// host-object class (`type_names::host_object_key`).
///
/// ABI: record types use keywords, built-in types use fixnums and host-object
/// classes their class name symbol, matching `cljn_type_key` in
/// `runtime/60_records_and_dispatch.c`.
pub(crate) fn key_for(
    typename: &str,
    records: &std::collections::HashSet<String>,
    deftypes: &HashMap<String, String>,
) -> Option<Ast> {
    if let Some(record) = crate::type_names::record_name(typename, records) {
        return Some(Ast::Keyword(record.to_string()));
    }
    if let Some(class) = deftype_class(typename, deftypes) {
        return Some(Ast::Symbol(class.to_string()));
    }
    if let Some(code) = crate::type_names::dispatch_code(typename) {
        return Some(Ast::Int(code));
    }
    crate::type_names::host_object_key(typename).map(|class| Ast::Symbol(class.to_string()))
}

impl Analyzer<'_> {
    /// The value of the record or `deftype` that the unqualified `name` names:
    /// the record's keyword or the type's class symbol, as `type` returns them.
    pub(crate) fn type_value(&self, name: &str) -> Option<Ast> {
        if self.records.contains(name) {
            return Some(Ast::Keyword(name.to_string()));
        }
        deftype_class(name, self.deftypes).map(|class| Ast::Symbol(class.to_string()))
    }
}

/// The class of the `deftype` that `typename` names, by its short name or its
/// class name (#433).
pub(crate) fn deftype_class<'t>(
    typename: &str,
    deftypes: &'t HashMap<String, String>,
) -> Option<&'t str> {
    deftypes
        .get(typename)
        .or_else(|| deftypes.values().find(|class| *class == typename))
        .map(String::as_str)
}

/// Parses either `[params] body...` or multi-arity method lists.
pub(crate) fn parse_methods(forms: &[SForm]) -> Option<Vec<MethodDecl>> {
    match forms.first().map(|f| f.node.strip_meta()) {
        Some(Form::Vector(_)) => {
            let (params, rest) = parse_params(&forms[0])?;
            Some(vec![(params, rest, forms[1..].to_vec())])
        }
        Some(Form::List(_)) => {
            let mut out = Vec::new();
            for m in forms {
                let Form::List(items) = m.node.strip_meta() else {
                    return None;
                };
                let (params, rest) = parse_params(items.first()?)?;
                out.push((params, rest, items[1..].to_vec()));
            }
            Some(out)
        }
        _ => None,
    }
}

/// Splits a parameter vector into fixed names and an optional rest name.
///
/// Returns `None` unless the vector is `[name* (& name)?]` with simple names, so
/// a form after the rest name is rejected instead of silently ignored.
pub(crate) fn parse_params(f: &SForm) -> Option<(Vec<String>, Option<String>)> {
    let Form::Vector(ps) = f.node.strip_meta() else {
        return None;
    };
    let mut out = Vec::new();
    let mut it = ps.iter();
    while let Some(p) = it.next() {
        match p.node.strip_meta() {
            Form::Symbol(pn) if pn.ns.is_none() && pn.name == "&" => {
                let r = it.next()?;
                return match r.node.strip_meta() {
                    Form::Symbol(rn)
                        if rn.ns.is_none() && rn.name != "&" && it.next().is_none() =>
                    {
                        Some((out, Some(rn.name.clone())))
                    }
                    _ => None,
                };
            }
            Form::Symbol(pn) if pn.ns.is_none() => out.push(pn.name.clone()),
            _ => return None, // destructuring fora do slice
        }
    }
    Some((out, None))
}

#[cfg(test)]
#[path = "../tests/unit/top_level/mod.rs"]
mod tests;
