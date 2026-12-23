//! `for`, `doseq` and `letfn` of the bootstrap interpreter (#1122, #873).
//!
//! Each macro expands to special forms the interpreter already evaluates.
//! The interpreter has no lazy sequences, so `for` is eager: every binding
//! becomes a `loop*` over `(seq coll)` that accumulates into a vector, with
//! the bindings nested from left to right. The modifiers wrap the step of the
//! binding they follow: `:let` binds, `:when` skips the element, and `:while`
//! ends that binding's loop, as on the JVM. `for` returns the accumulated
//! elements as a list; `doseq` runs the same loops for their effects and
//! returns nil.
//!
//! `letfn` binds each name to a forwarding function that calls the real one
//! through a cell, then stores the real functions, so the bodies can call
//! each other in any order. A function calls itself directly through the name
//! of its own `fn*`.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// The macros this module expands.
pub(crate) const MACROS: [&str; 3] = ["for", "doseq", "letfn"];

/// Expands the `for`, `doseq` or `letfn` call with `args`, naming its locals
/// after the fresh `temp`.
///
/// # Errors
///
/// Returns the Portuguese message for a malformed binding vector or letfn spec.
pub(crate) fn expand(name: &str, args: &[SForm], span: Span, temp: &str) -> Result<SForm, String> {
    let build = Builder { span, temp };
    match name {
        "letfn" => build.letfn(args),
        _ => build.comprehension(name, args),
    }
}

/// A `:let`, `:when` or `:while` modifier and its form.
#[derive(Debug, PartialEq)]
enum Modifier<'f> {
    Let(&'f SForm),
    When(&'f SForm),
    While(&'f SForm),
}

/// One `pattern coll` binding and the modifiers that follow it.
#[derive(Debug, PartialEq)]
struct Binding<'f> {
    pattern: &'f SForm,
    coll: &'f SForm,
    modifiers: Vec<Modifier<'f>>,
}

/// Groups the items of a binding vector of macro `name` into bindings.
///
/// # Errors
///
/// Fails for an odd number of items, an unknown modifier keyword, a modifier
/// before the first binding, or no binding at all.
fn parse_bindings<'f>(name: &str, items: &'f [SForm]) -> Result<Vec<Binding<'f>>, String> {
    if !items.len().is_multiple_of(2) {
        return Err(format!("{name} requer pares de bindings"));
    }
    let mut bindings: Vec<Binding<'f>> = Vec::new();
    for pair in items.chunks_exact(2) {
        let Some(modifier) = modifier(&pair[0], &pair[1]) else {
            bindings.push(Binding {
                pattern: &pair[0],
                coll: &pair[1],
                modifiers: Vec::new(),
            });
            continue;
        };
        let binding = bindings
            .last_mut()
            .ok_or_else(|| format!("{name}: modificador antes do primeiro binding"))?;
        binding
            .modifiers
            .push(modifier.map_err(|key| format!("{name}: modificador desconhecido :{key}"))?);
    }
    if bindings.is_empty() {
        return Err(format!("{name} requer ao menos um binding"));
    }
    Ok(bindings)
}

/// The modifier that `key` introduces, an unknown keyword's name as the
/// error, or `None` when `key` is a binding pattern.
fn modifier<'f>(key: &SForm, value: &'f SForm) -> Option<Result<Modifier<'f>, String>> {
    let Form::Keyword(name) = key.node.strip_meta() else {
        return None;
    };
    if name.ns.is_some() {
        return Some(Err(name.to_string()));
    }
    Some(match name.name.as_str() {
        "let" => Ok(Modifier::Let(value)),
        "when" => Ok(Modifier::When(value)),
        "while" => Ok(Modifier::While(value)),
        other => Err(other.to_string()),
    })
}

/// Builds expansion forms at one span, with locals named after `temp`.
struct Builder<'t> {
    span: Span,
    temp: &'t str,
}

impl Builder<'_> {
    fn node(&self, form: Form) -> SForm {
        Spanned::new(form, self.span)
    }

    fn sym(&self, name: &str) -> SForm {
        self.node(Form::sym(name))
    }

    fn list(&self, items: Vec<SForm>) -> SForm {
        self.node(Form::List(items))
    }

    fn vector(&self, items: Vec<SForm>) -> SForm {
        self.node(Form::Vector(items))
    }

    /// `clojure.core/name`, which a local of the macro's caller cannot shadow.
    fn core(&self, name: &str) -> SForm {
        self.node(Form::Symbol(Name::qualified("clojure.core", name)))
    }

    /// `(clojure.core/f args...)`.
    fn call(&self, f: &str, args: Vec<SForm>) -> SForm {
        let mut items = vec![self.core(f)];
        items.extend(args);
        self.list(items)
    }

    /// `(head prefix... body...)`.
    fn wrap(&self, head: &str, prefix: Vec<SForm>, body: &[SForm]) -> SForm {
        let mut items = vec![self.sym(head)];
        items.extend(prefix);
        items.extend(body.iter().cloned());
        self.list(items)
    }

    /// The expansion of `(for [bindings] body)` or `(doseq [bindings] body...)`.
    fn comprehension(&self, name: &str, args: &[SForm]) -> Result<SForm, String> {
        let vector_error = || format!("{name} requer um vetor de bindings");
        let (bindings, body) = args.split_first().ok_or_else(vector_error)?;
        let Form::Vector(items) = bindings.node.strip_meta() else {
            return Err(vector_error());
        };
        if name == "doseq" && items.is_empty() {
            // As on the JVM, a doseq without bindings runs its body once.
            return Ok(self.wrap("do", Vec::new(), body));
        }
        let bindings = parse_bindings(name, items)?;
        let mut inner = if name == "for" {
            self.vector(vec![self.wrap("do", Vec::new(), body)])
        } else {
            let mut effects = vec![self.sym("do")];
            effects.extend(body.iter().cloned());
            effects.push(self.vector(Vec::new()));
            self.list(effects)
        };
        for (level, binding) in bindings.iter().enumerate().rev() {
            inner = self.binding_loop(level, binding, inner);
        }
        Ok(if name == "for" {
            self.call("apply", vec![self.core("list"), inner])
        } else {
            self.list(vec![self.sym("do"), inner, self.node(Form::Nil)])
        })
    }

    /// The loop of binding number `level`, whose step adds the vector `inner`
    /// computes to the accumulator:
    /// `(loop* [s (seq coll) a []] (if s (let [pattern (first s)] step) a))`.
    fn binding_loop(&self, level: usize, binding: &Binding<'_>, inner: SForm) -> SForm {
        let seq = self.sym(&format!("{}_s{level}", self.temp));
        let acc = self.sym(&format!("{}_a{level}", self.temp));
        let next = self.call("next", vec![seq.clone()]);
        let added = self.call("into", vec![acc.clone(), inner]);
        let skip = self.list(vec![self.sym("recur"), next.clone(), acc.clone()]);
        let mut step = self.list(vec![self.sym("recur"), next, added]);
        for modifier in binding.modifiers.iter().rev() {
            step = match modifier {
                Modifier::Let(pairs) => self.list(vec![self.sym("let"), (*pairs).clone(), step]),
                Modifier::When(test) => {
                    self.list(vec![self.sym("if"), (*test).clone(), step, skip.clone()])
                }
                Modifier::While(test) => {
                    self.list(vec![self.sym("if"), (*test).clone(), step, acc.clone()])
                }
            };
        }
        let first = self.call("first", vec![seq.clone()]);
        let element = self.list(vec![
            self.sym("let"),
            self.vector(vec![binding.pattern.clone(), first]),
            step,
        ]);
        let start = self.call("seq", vec![binding.coll.clone()]);
        self.list(vec![
            self.sym("loop*"),
            self.vector(vec![
                seq.clone(),
                start,
                acc.clone(),
                self.vector(Vec::new()),
            ]),
            self.list(vec![self.sym("if"), seq, element, acc]),
        ])
    }

    /// The expansion of `(letfn [(name [params] body...)...] body...)`:
    /// `(let* [cell (atom nil)... name (fn* [& a] (apply @cell a))...]
    /// (reset! cell (fn* name [params] body...))... body...)`.
    fn letfn(&self, args: &[SForm]) -> Result<SForm, String> {
        let (specs, body) = args.split_first().ok_or_else(spec_error)?;
        let Form::Vector(specs) = specs.node.strip_meta() else {
            return Err(spec_error());
        };
        let rest = self.sym(&format!("{}_args", self.temp));
        let mut cells = Vec::new();
        let mut forwards = Vec::new();
        let mut stores = Vec::new();
        for (index, spec) in specs.iter().enumerate() {
            let (name, function) = letfn_spec(spec)?;
            let cell = self.sym(&format!("{}_{index}", self.temp));
            cells.extend([cell.clone(), self.call("atom", vec![self.node(Form::Nil)])]);
            let target = self.call("deref", vec![cell.clone()]);
            let call = self.call("apply", vec![target, rest.clone()]);
            let params = self.vector(vec![self.sym("&"), rest.clone()]);
            forwards.extend([name.clone(), self.list(vec![self.sym("fn*"), params, call])]);
            let real = self.wrap("fn*", vec![name.clone()], function);
            stores.push(self.call("reset!", vec![cell, real]));
        }
        cells.extend(forwards);
        stores.extend(body.iter().cloned());
        Ok(self.wrap("let*", vec![self.vector(cells)], &stores))
    }
}

/// The message for a malformed letfn binding vector.
fn spec_error() -> String {
    "letfn requer especificações (nome [params] corpo...)".to_string()
}

/// The name of a `(name [params] body...)` letfn spec and the method forms
/// after it.
fn letfn_spec(spec: &SForm) -> Result<(&SForm, &[SForm]), String> {
    let Form::List(items) = spec.node.strip_meta() else {
        return Err(spec_error());
    };
    match items.split_first() {
        Some((name, function)) if is_local_name(name) && !function.is_empty() => {
            Ok((name, function))
        }
        _ => Err(spec_error()),
    }
}

/// Whether `form` is an unqualified symbol.
fn is_local_name(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(name) if name.ns.is_none())
}

#[cfg(test)]
#[path = "../tests/unit/iteration/mod.rs"]
mod tests;
