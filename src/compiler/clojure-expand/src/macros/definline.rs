//! `definline` (#1303).
//!
//! On the JVM `(definline name doc? attrs? [params] template)` defines a
//! function whose body is `(apply (fn [params] template) params)`, the template
//! evaluated at expansion time on the parameter symbols, and stores the template
//! function as the Var's `:inline` metadata. Neither engine evaluates arbitrary
//! code while expanding a core macro, but a template is a syntax-quote, which
//! the reader has turned into calls of `seq`, `concat`, `list`, `apply` of
//! `vector`, `hash-set` or `hash-map`, `with-meta` and `quote`. [`Template`]
//! evaluates exactly those calls symbolically, with each parameter standing for
//! its own symbol, so
//!
//! ```text
//! (definline twice [x] `(* 2 ~x))
//! => (do (clojure.core/defn twice [x] (clojure.core/* 2 x)) (var twice))
//! ```
//!
//! A template with any other call, or that splices a parameter, is left
//! unexpanded and reported by the analyzer. The `:inline` metadata is not
//! stored: inlining is an optimization the native compiler does not perform.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// The expansion of `(definline name ...)` with operands `args` at `span`, or
/// `None` for another macro name, a malformed call or a template outside the
/// syntax-quote calls [`Template`] evaluates.
pub fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    if name != "definline" {
        return None;
    }
    let (fname, rest) = args.split_first()?;
    if !matches!(fname.node.strip_meta(), Form::Symbol(n) if n.ns.is_none()) {
        return None;
    }
    let at = rest
        .iter()
        .position(|form| matches!(form.node.strip_meta(), Form::Vector(_)))?;
    let (attributes, tail) = rest.split_at(at);
    let [params, template] = tail else {
        return None;
    };
    let body = Template::of(params)?.eval(template)?;
    let node = |form: Form| Spanned::new(form, span);
    let mut defn = vec![crate::core_symbol("defn", span), fname.clone()];
    defn.extend(attributes.iter().cloned());
    defn.extend([params.clone(), body]);
    Some(node(Form::List(vec![
        node(Form::sym("do")),
        node(Form::List(defn)),
        node(Form::List(vec![node(Form::sym("var")), fname.clone()])),
    ])))
}

/// The symbolic evaluator of a `definline` template: its parameters stand for
/// their own symbols.
struct Template<'a> {
    params: Vec<&'a str>,
}

impl<'a> Template<'a> {
    /// The evaluator of parameter vector `params`, or `None` when a parameter
    /// is not a simple symbol, such as `&` or a destructuring pattern.
    fn of(params: &'a SForm) -> Option<Self> {
        let Form::Vector(items) = params.node.strip_meta() else {
            return None;
        };
        let params = items
            .iter()
            .map(|item| match item.node.strip_meta() {
                Form::Symbol(n) if n.ns.is_none() && n.name != "&" => Some(n.name.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self { params })
    }

    /// The value of template `form`: a parameter symbol, a literal, or one of
    /// the syntax-quote calls; `None` for anything else.
    fn eval(&self, form: &SForm) -> Option<SForm> {
        match form.node.strip_meta() {
            Form::Symbol(n) if n.ns.is_none() && self.params.contains(&n.name.as_str()) => {
                Some(form.clone())
            }
            Form::List(items) => self.eval_call(items, form.span),
            Form::Nil
            | Form::Bool(_)
            | Form::Int(_)
            | Form::Float(_)
            | Form::Char(_)
            | Form::Str(_)
            | Form::Keyword(_) => Some(form.clone()),
            _ => None,
        }
    }

    /// The value of call `items` at `span`: `quote`, or `seq`, `concat`,
    /// `list`, `apply` and `with-meta` of `clojure.core`.
    fn eval_call(&self, items: &[SForm], span: Span) -> Option<SForm> {
        let (head, args) = items.split_first()?;
        let Form::Symbol(head) = head.node.strip_meta() else {
            return None;
        };
        let node = |form: Form| Some(Spanned::new(form, span));
        match (head.ns.as_deref(), head.name.as_str(), args) {
            (None, "quote", [quoted]) => Some(quoted.clone()),
            (Some("clojure.core"), "seq", [arg]) => {
                let items = self.items(arg)?;
                node(if items.is_empty() {
                    Form::Nil
                } else {
                    Form::List(items)
                })
            }
            (Some("clojure.core"), "concat", parts) => node(Form::List(self.concat(parts)?)),
            (Some("clojure.core"), "list", parts) => node(Form::List(self.eval_all(parts)?)),
            (Some("clojure.core"), "apply", [builder, arg]) => self.collection(builder, arg, span),
            (Some("clojure.core"), "with-meta", [form, meta]) => node(Form::Meta {
                meta: Box::new(self.eval(meta)?),
                form: Box::new(self.eval(form)?),
            }),
            _ => None,
        }
    }

    /// `(apply builder arg)` at `span` for `builder` `vector`, `hash-set` or
    /// `hash-map` of `clojure.core`.
    fn collection(&self, builder: &SForm, arg: &SForm, span: Span) -> Option<SForm> {
        let Form::Symbol(builder) = builder.node.strip_meta() else {
            return None;
        };
        if builder.ns.as_deref() != Some("clojure.core") {
            return None;
        }
        let items = self.items(arg)?;
        let node = match builder.name.as_str() {
            "vector" => Form::Vector(items),
            "hash-set" => Form::Set(items),
            "hash-map" => Form::Map(pairs(items)?),
            _ => return None,
        };
        Some(Spanned::new(node, span))
    }

    /// The items of the sequence `form` evaluates to: a list or vector, or
    /// nil for none.
    fn items(&self, form: &SForm) -> Option<Vec<SForm>> {
        match self.eval(form)?.node {
            Form::List(items) | Form::Vector(items) => Some(items),
            Form::Nil => Some(Vec::new()),
            _ => None,
        }
    }

    /// The items of `(concat parts...)`.
    fn concat(&self, parts: &[SForm]) -> Option<Vec<SForm>> {
        let mut items = Vec::new();
        for part in parts {
            items.extend(self.items(part)?);
        }
        Some(items)
    }

    /// The values of `forms`, in order.
    fn eval_all(&self, forms: &[SForm]) -> Option<Vec<SForm>> {
        forms.iter().map(|form| self.eval(form)).collect()
    }
}

/// The key/value pairs of the flat `items`, or `None` for an odd count.
fn pairs(items: Vec<SForm>) -> Option<Vec<(SForm, SForm)>> {
    if !items.len().is_multiple_of(2) {
        return None;
    }
    let mut items = items.into_iter();
    let mut pairs = Vec::new();
    while let (Some(key), Some(value)) = (items.next(), items.next()) {
        pairs.push((key, value));
    }
    Some(pairs)
}

#[cfg(test)]
#[path = "../../tests/unit/macros/definline/mod.rs"]
mod tests;
