//! The forms a type definition of the build-time interpreter evaluates
//! (#1267): its constructors `->T` and `map->T`, the protocol extensions of
//! its inline methods, whose bodies bind the immutable fields and read the
//! mutable ones in place, and the constructor and
//! field-read calls that its interop lowers to.

use super::mutable::{rewrite_body, MutableFields};
use super::Shape;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Builds the forms of one type definition at the span of its form.
pub(super) struct Builder<'b> {
    pub(super) span: Span,
    pub(super) class: &'b str,
    pub(super) shape: &'b Shape,
}

impl Builder<'_> {
    fn node(&self, form: Form) -> SForm {
        Spanned::new(form, self.span)
    }

    fn list(&self, items: Vec<SForm>) -> SForm {
        self.node(Form::List(items))
    }

    fn symbol(&self, name: &str) -> SForm {
        self.node(Form::Symbol(Name::simple(name)))
    }

    /// The field symbols, the parameters of the positional constructor.
    fn field_symbols(&self) -> Vec<SForm> {
        self.shape.fields.iter().map(|f| self.symbol(f)).collect()
    }

    /// `(def ->Name (fn [fields] ...))` and, for a record,
    /// `(def map->Name (fn [m] (__map->record 'class [keys] m)))`.
    pub(super) fn constructors(&self, name: &str) -> Vec<SForm> {
        let fields = self.field_symbols();
        let call = constructor_call(self.class, self.shape, fields.clone(), self.span);
        let fn_form = |params: Vec<SForm>, body: SForm| {
            let params = self.node(Form::Vector(params));
            self.list(vec![
                clojure_expand::core_symbol("fn", self.span),
                params,
                body,
            ])
        };
        let def = |prefix: &str, value: SForm| {
            let var = self.symbol(&format!("{prefix}{name}"));
            self.list(vec![self.symbol("def"), var, value])
        };
        let mut forms = vec![def("->", fn_form(fields, call))];
        if self.shape.record {
            let map = self.symbol("m");
            let from_map = self.list(vec![
                self.symbol("__map->record"),
                quoted(self.class, self.span),
                field_keys(self.shape, self.span),
                map.clone(),
            ]);
            forms.push(def("map->", fn_form(vec![map], from_map)));
        }
        forms
    }

    /// `(__extend-inline! P 'class {"m" (fn ([this ...] body) ...) ...})` for
    /// the method lists `methods` of protocol section `protocol`; the arities
    /// of a method name join one function. An inline implementation has no
    /// `:impls` entry, as on the JVM (#1357).
    pub(super) fn extension(&self, protocol: &SForm, methods: &[SForm]) -> SForm {
        let mut arities: Vec<(String, Vec<SForm>)> = Vec::new();
        for method in methods {
            let Some((name, arity)) = self.arity(method) else {
                continue;
            };
            match arities.iter_mut().find(|(n, _)| *n == name) {
                Some((_, list)) => list.push(arity),
                None => arities.push((name, vec![arity])),
            }
        }
        let entries = arities
            .into_iter()
            .map(|(name, list)| {
                let mut function = vec![clojure_expand::core_symbol("fn", self.span)];
                function.extend(list);
                (self.node(Form::Str(name)), self.list(function))
            })
            .collect();
        let methods = self.node(Form::Map(entries));
        let quoted = quoted(self.class, self.span);
        self.list(vec![
            self.symbol("__extend-inline!"),
            protocol.clone(),
            quoted,
            methods,
        ])
    }

    /// The name and arity `([this ...] (let [fields] body...))` of method
    /// list `(name [this ...] body...)`.
    fn arity(&self, method: &SForm) -> Option<(String, SForm)> {
        let Form::List(items) = method.node.strip_meta() else {
            return None;
        };
        let [name, params, body @ ..] = items.as_slice() else {
            return None;
        };
        let Form::Symbol(name) = name.node.strip_meta() else {
            return None;
        };
        let receiver = self.symbol(RECEIVER);
        let (method_params, mut bindings) = match receiver_param(params) {
            Some(this) => (
                with_receiver(params, &receiver),
                vec![this.clone(), receiver.clone()],
            ),
            None => (params.clone(), Vec::new()),
        };
        bindings.extend(self.field_bindings(params, &receiver));
        let mut let_form = vec![
            clojure_expand::core_symbol("let", self.span),
            self.node(Form::Vector(bindings)),
        ];
        let_form.extend(self.body(params, &receiver, body));
        let arity = self.list(vec![method_params, self.list(let_form)]);
        Some((name.name.clone(), arity))
    }

    /// `body`, of a method with parameter vector `params` whose receiver is
    /// bound to `receiver`, with its mutable fields read and written in
    /// place ([`super::mutable`]).
    fn body(&self, params: &SForm, receiver: &SForm, body: &[SForm]) -> Vec<SForm> {
        if receiver_param(params).is_none() {
            return body.to_vec();
        }
        let fields = self
            .shape
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| self.shape.mutable.contains(field))
            .map(|(index, field)| (field.as_str(), index))
            .collect();
        let mut cells = MutableFields {
            this: receiver,
            class: self.class,
            fields,
            span: self.span,
        };
        rewrite_body(&mut cells, params, body)
    }

    /// The `let` bindings of the fields a method with parameter vector
    /// `params` sees: each field no parameter shadows, read from `receiver`,
    /// the hidden name of the first parameter; none when that parameter is
    /// not a symbol.
    fn field_bindings(&self, params: &SForm, receiver: &SForm) -> Vec<SForm> {
        let Form::Vector(params) = params.node.strip_meta() else {
            return Vec::new();
        };
        let names: Vec<&str> = params
            .iter()
            .filter_map(|param| match param.node.strip_meta() {
                Form::Symbol(name) => Some(name.name.as_str()),
                _ => None,
            })
            .collect();
        if params
            .first()
            .is_none_or(|p| !matches!(p.node.strip_meta(), Form::Symbol(_)))
        {
            return Vec::new();
        }
        let indices = |index: usize| vec![(self.class.to_owned(), index)];
        self.shape
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| {
                !names.contains(&field.as_str()) && !self.shape.mutable.contains(field)
            })
            .flat_map(|(index, field)| {
                let read = field_read(receiver.clone(), &indices(index), field, self.span);
                [self.symbol(field), read]
            })
            .collect()
    }
}

/// The hidden name of a method's receiver, so that a local the body binds
/// under the receiver's own name, such as a `catch` of `_`, does not change
/// the instance whose fields it reads (#1387).
const RECEIVER: &str = "__cljn_type_this";

/// The receiver of parameter vector `params`, its first parameter, when it
/// is a symbol.
fn receiver_param(params: &SForm) -> Option<&SForm> {
    match params.node.strip_meta() {
        Form::Vector(params) => params
            .first()
            .filter(|p| matches!(p.node.strip_meta(), Form::Symbol(_))),
        _ => None,
    }
}

/// `params` with its first parameter renamed to `receiver`.
fn with_receiver(params: &SForm, receiver: &SForm) -> SForm {
    let Form::Vector(items) = params.node.strip_meta() else {
        return params.clone();
    };
    let mut items = items.clone();
    items[0] = receiver.clone();
    Spanned::new(Form::Vector(items), params.span)
}

/// The distinct names of method lists `methods`, `(name [params] body...)`.
pub(super) fn method_names(methods: &[SForm]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for method in methods {
        let Form::List(items) = method.node.strip_meta() else {
            continue;
        };
        let Some(Form::Symbol(name)) = items.first().map(|head| head.node.strip_meta()) else {
            continue;
        };
        if !names.contains(&name.name) {
            names.push(name.name.clone());
        }
    }
    names
}

/// `(quote class)` at `span`.
fn quoted(class: &str, span: Span) -> SForm {
    let symbol = |name: &str| Spanned::new(Form::Symbol(Name::simple(name)), span);
    Spanned::new(Form::List(vec![symbol("quote"), symbol(class)]), span)
}

/// The vector of the field keywords of `shape` at `span`.
fn field_keys(shape: &Shape, span: Span) -> SForm {
    let keys = shape
        .fields
        .iter()
        .map(|field| Spanned::new(Form::Keyword(Name::simple(field)), span))
        .collect();
    Spanned::new(Form::Vector(keys), span)
}

/// The call that builds an instance of `class`, of shape `shape`, from the
/// field value forms `args`.
pub(super) fn constructor_call(class: &str, shape: &Shape, args: Vec<SForm>, span: Span) -> SForm {
    let symbol = |name: &str| Spanned::new(Form::Symbol(Name::simple(name)), span);
    let values = Spanned::new(Form::Vector(args), span);
    let items = match shape.record {
        true => vec![
            symbol("__new-record"),
            quoted(class, span),
            field_keys(shape, span),
            values,
        ],
        false => vec![symbol("__new-type"), quoted(class, span), values],
    };
    Spanned::new(Form::List(items), span)
}

/// `(__type-field target {"class" index ...} :field)`: the read of field
/// `field` of `target`, a record or an instance of one of the `classes`.
pub(super) fn field_read(
    target: SForm,
    classes: &[(String, usize)],
    field: &str,
    span: Span,
) -> SForm {
    let node = |form: Form| Spanned::new(form, span);
    let indices = classes
        .iter()
        .map(|(class, index)| {
            let index = i64::try_from(*index).unwrap_or(i64::MAX);
            (node(Form::Str(class.clone())), node(Form::Int(index)))
        })
        .collect();
    node(Form::List(vec![
        node(Form::Symbol(Name::simple("__type-field"))),
        target,
        node(Form::Map(indices)),
        node(Form::Keyword(Name::simple(field))),
    ]))
}
