//! Bootstrap interpreter for the source-level subset.
//!
//! [`Interp`] reads and evaluates Clojure forms with [`clojure_value::Value`],
//! installs fundamental primitives from Rust, and can load the self-hosted
//! bootstrap library in [`CORE_CLJ`]. It is useful for frontend execution and
//! macro bootstrap work. It is not the execution engine for generated programs:
//! native objects use the tagged C runtime owned by `clojure-codegen`.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::{Closure, List, Scope, Value};
use fn_method::parse_method;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

mod callable_data;
mod code_ns;
mod compiler_vars;
mod core_on_demand;
mod core_regex;
mod core_tranche;
mod data_readers;
mod dynamic;
mod exceptions;
mod expansion_state;
mod fn_method;
mod gensym;
mod go_blocks;
mod host;
mod host_interop;
mod host_methods;
mod inventory;
mod jvm_errors;
mod lazy;
mod lazy_steps;
mod literals;
mod loader;
mod multimethods;
mod namespace;
mod native_errors;
mod output;
mod pattern;
mod primitives;
mod protocols;
mod reading;
mod references;
mod resources;
mod shared_macros;
mod stack_guard;
mod strings;
mod to_form;
mod try_form;
mod types;
mod user_macros;
mod vars;
mod walk;
pub use core_on_demand::CompiledDefinitions;
pub use data_readers::DataReaderVars;
pub use gensym::GensymCounter;
pub use inventory::Support;
pub use to_form::{form_to_value, value_to_form, value_to_form_from, Origins};

/// Minimal bootstrap `clojure.core` written in the interpreted subset.
pub const CORE_CLJ: &str = include_str!("core.clj");

/// Interpreter failure with an optional source range.
#[derive(Debug, Clone)]
pub struct EvalError {
    /// User-facing Portuguese error text.
    pub msg: String,
    /// Source form responsible for the failure, when known.
    pub span: Option<Span>,
}

impl EvalError {
    /// Error without a source range.
    fn new(msg: impl Into<String>) -> EvalError {
        EvalError {
            msg: msg.into(),
            span: None,
        }
    }
    /// Error located at `span`.
    fn at(msg: impl Into<String>, span: Span) -> EvalError {
        EvalError {
            msg: msg.into(),
            span: Some(span),
        }
    }
}

/// Internal non-local control flow for an error, a thrown exception or `recur`.
///
/// INVARIANT: only loop and function invocation boundaries consume `Recur`.
/// Reaching a top-level boundary is converted into an [`EvalError`].
enum Control {
    Err(EvalError),
    Recur(Vec<Value>),
    /// An exception raised by `throw`, with the span of that `throw` (#921).
    Thrown(Value, Option<Span>),
    /// An interpreter error that a `catch` sees as the JVM exception value,
    /// such as an `ArityException` (#1282); uncaught, it reports the error.
    Typed(EvalError, Value),
}

impl From<EvalError> for Control {
    fn from(e: EvalError) -> Self {
        Control::Err(e)
    }
}

/// Outcome of evaluating a form: a value, or an error or `recur` in flight.
type E = Result<Value, Control>;

/// Mutable state of one bootstrap interpreter.
///
/// Globals occupy a flat table in this bootstrap implementation. Lexical
/// bindings live in immutable [`Scope`] chains, and output is captured instead
/// of being written directly to a process stream.
pub struct Interp {
    globals: HashMap<String, Value>,
    macros: std::collections::HashSet<&'static str>,
    current_ns: String,
    /// `:require … :as` aliases of the current `ns` form, alias to namespace.
    aliases: HashMap<String, String>,
    /// Names the current `ns` form refers from other namespaces.
    referrals: namespace::Referrals,
    /// `ns/name` of each `defonce` evaluated so far (#1113).
    onces: std::collections::HashSet<String>,
    /// User macros `macroexpand` may call, by `name` and `ns/name` (#1114).
    user_macros: HashMap<String, Value>,
    /// The thread-binding frames pushed and not yet popped (#1195).
    frames: dynamic::Frames,
    /// Functions the compiled core defines, which `resolve` finds even when
    /// the interpreter does not define them (#874).
    compiled_core: Rc<std::collections::HashSet<String>>,
    /// The compiled-core definitions loaded on first use (#1235).
    compiled_definitions: Rc<CompiledDefinitions>,
    /// Output buffer shared with the installed `print` and `println` primitives.
    ///
    /// Prefer [`Self::take_output`] or [`Self::peek_output`] unless a primitive
    /// needs direct shared access.
    pub output: Rc<RefCell<String>>,
    /// The text printed to `*err*`; see [`Self::take_errors`] (#1195).
    errors: Rc<RefCell<String>>,
    gensym: GensymCounter,
    /// Stack budget of interpreted calls (#1126).
    stack: stack_guard::StackGuard,
    /// Source roots of required namespaces, and those loaded (#1193).
    loader: loader::SourceLoader,
    /// Interned Vars and namespace objects (#1194).
    vars: vars::Registry,
    /// The namespace the evaluated code resolves names in (#1197).
    code_namespaces: code_ns::CodeNamespaces,
    /// The types `deftype` and `defrecord` declared (#1267).
    types: types::Types,
}

impl Default for Interp {
    fn default() -> Self {
        Self::new()
    }
}

impl Interp {
    /// Creates an interpreter with Rust primitives and an empty global scope.
    ///
    /// The self-hosted [`CORE_CLJ`] library is not loaded; use
    /// [`Self::with_core`] for a ready-to-evaluate instance.
    pub fn new() -> Interp {
        Interp::with_gensym(GensymCounter::default())
    }

    /// Creates an interpreter whose generated names come from `counter`.
    pub(crate) fn with_gensym(counter: GensymCounter) -> Interp {
        let mut it = Interp {
            globals: HashMap::new(),
            macros: ["defn", "defn-"]
                .into_iter()
                .chain(multimethods::MACROS)
                .chain(protocols::MACROS)
                .chain(shared_macros::SHARED_MACROS)
                .collect(),
            current_ns: "user".to_string(),
            aliases: HashMap::new(),
            referrals: namespace::Referrals::default(),
            onces: std::collections::HashSet::new(),
            user_macros: HashMap::new(),
            frames: dynamic::Frames::default(),
            compiled_core: Rc::default(),
            compiled_definitions: Rc::default(),
            output: Rc::new(RefCell::new(String::new())),
            errors: Rc::new(RefCell::new(String::new())),
            gensym: counter,
            stack: stack_guard::StackGuard::new(stack_guard::DEFAULT_STACK_BUDGET),
            loader: loader::SourceLoader::default(),
            code_namespaces: code_ns::CodeNamespaces::default(),
            types: types::Types::default(),
            vars: vars::Registry::default(),
        };
        primitives::install(&mut it);
        host::install_natives(&mut it);
        host_methods::install(&mut it);
        host_interop::install(&mut it);
        expansion_state::install(&mut it);
        references::install(&mut it);
        strings::install(&mut it);
        core_regex::install(&mut it);
        exceptions::install(&mut it);
        reading::install(&mut it);
        resources::install(&mut it);
        compiler_vars::install(&mut it);
        vars::install(&mut it);
        dynamic::install(&mut it);
        output::install(&mut it);
        lazy::install(&mut it);
        types::install(&mut it);
        it.set_namespace("user");
        it
    }

    /// Allows interpreted calls `bytes` of stack below the first call before
    /// they throw `java.lang.StackOverflowError`, replacing the 1 MiB default.
    /// The thread must have that much stack to spare (#1126).
    pub fn set_stack_budget(&mut self, bytes: usize) {
        self.stack = stack_guard::StackGuard::new(bytes);
    }

    /// Removes and returns all captured program output, encoded as the JVM
    /// writes it ([`output::encoded`]).
    pub fn take_output(&self) -> String {
        output::encoded(std::mem::take(&mut self.output.borrow_mut()))
    }

    /// Removes and returns all text printed to `*err*`, encoded as output.
    pub fn take_errors(&self) -> String {
        output::encoded(std::mem::take(&mut self.errors.borrow_mut()))
    }

    /// Clones the captured output without clearing it.
    pub fn peek_output(&self) -> String {
        self.output.borrow().clone()
    }

    /// Creates an interpreter and evaluates the embedded bootstrap core.
    ///
    /// # Errors
    ///
    /// Returns the user-facing message from a reader or evaluation failure in
    /// the embedded core.
    pub fn with_core() -> Result<Interp, String> {
        Interp::with_core_and_gensym(GensymCounter::default())
    }

    /// Defines or replaces one global value, and the `clojure.core/` entry
    /// of a simple name the loaded core holds, which unqualified references
    /// prefer (#1197).
    pub fn define(&mut self, name: impl Into<String>, v: Value) {
        let name = name.into();
        let core = format!("clojure.core/{name}");
        if let Some(entry) = self.globals.get_mut(&core) {
            *entry = v.clone();
        }
        self.globals.insert(name, v);
    }

    /// Borrows a global value by its unqualified storage name.
    pub fn get_global(&self, name: &str) -> Option<&Value> {
        self.globals.get(name)
    }

    /// Reads and evaluates every top-level form in source order.
    ///
    /// The last value is returned, or `nil` when `text` contains no forms.
    /// Definitions mutate this interpreter and remain available to later calls.
    ///
    /// # Errors
    ///
    /// Returns a reader error prefixed with `name`, or the first evaluation
    /// error. Spans use source ID zero and byte offsets into `text`.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_interp::Interp;
    /// use clojure_value::Value;
    ///
    /// let mut interpreter = Interp::new();
    /// assert_eq!(
    ///     interpreter.eval_source("example.clj", "(+ 20 22)").unwrap(),
    ///     Value::Int(42),
    /// );
    /// ```
    pub fn eval_source(&mut self, name: &str, text: &str) -> Result<Value, EvalError> {
        let forms = clojure_reader::read_all(0, text).map_err(|d| read_error(name, d))?;
        let mut last = Value::Nil;
        for f in &forms {
            last = self.eval_top(f)?;
        }
        Ok(last)
    }

    /// Evaluates one form without an enclosing lexical environment.
    ///
    /// # Errors
    ///
    /// Returns evaluation failures and rejects a `recur` that escapes its legal
    /// loop or function boundary.
    pub fn eval_top(&mut self, form: &SForm) -> Result<Value, EvalError> {
        self.eval(form, &None)
            .map_err(|c| c.into_error(|| EvalError::at("`recur` fora de loop/fn", form.span)))
    }

    /// Invokes global `-main` with no arguments when it is defined.
    ///
    /// A missing entry point returns `nil`.
    ///
    /// # Errors
    ///
    /// Returns invocation, arity, or evaluation errors from `-main`.
    pub fn call_main(&mut self) -> Result<Value, EvalError> {
        if let Some(f) = self.globals.get("-main").cloned() {
            self.invoke(&f, vec![], None)
                .map_err(|c| c.into_error(|| EvalError::new("`recur` inválido em -main")))
        } else {
            Ok(Value::Nil)
        }
    }

    // -- Evaluation -------------------------------------------------------

    /// Evaluates `form` in `env`. Symbols resolve, collection literals evaluate their
    /// items (`=` map keys or set items throw, see [`literals`]), lists go through
    /// `eval_list`, and every other form evaluates to itself.
    fn eval(&mut self, form: &SForm, env: &Option<Rc<Scope>>) -> E {
        match &form.node {
            Form::Symbol(n) => self.resolve_symbol(n, env, form.span),
            Form::Vector(items) => {
                let mut v = Vec::with_capacity(items.len());
                for it in items {
                    v.push(self.eval(it, env)?);
                }
                Ok(Value::Vector(clojure_value::PVec::from(v)))
            }
            Form::Set(items) => self.eval_set_literal(items, env, form.span),
            Form::Map(pairs) => self.eval_map_literal(pairs, env, form.span),
            Form::Meta { meta, form } => self.eval_annotated(meta, form, env),
            Form::List(items) => self.eval_list(items, env, form.span),
            _ => Ok(form_to_value(form)),
        }
    }

    /// Resolves `n`: an unqualified name in the lexical scope first, then a global by
    /// its qualified name and finally by its simple name.
    fn resolve(&self, n: &Name, env: &Option<Rc<Scope>>, span: Span) -> E {
        if n.ns.is_none() {
            if let Some(scope) = env {
                if let Some(v) = scope.lookup(&n.name) {
                    return Ok(v);
                }
            }
        }
        if let Some(v) = self.global(n) {
            return Ok(v.clone());
        }
        let message = match self.unbound_var(n) {
            Some(var) => format!("Var {var} is unbound."),
            None => format!("símbolo não resolvido: {n}"),
        };
        Err(Control::Err(EvalError::at(message, span)))
    }

    /// Evaluates a list. `()` is the empty list; a special-form or bootstrap-macro
    /// head dispatches to its handler; anything else is an eager call.
    fn eval_list(&mut self, items: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let Some((head, args)) = items.split_first() else {
            // An empty source list evaluates to the empty list value.
            return Ok(Value::List(List::empty()));
        };

        // A `go` block of core.async is rewritten as the compiled program
        // rewrites it (#1247).
        if let Some(rewritten) = self.go_block(items, env, span)? {
            return self.eval(&rewritten, env);
        }
        // A user macro the code defined expands first, unless a local shadows
        // it (#1234); then special forms and bootstrap macros.
        if let Some(expanded) = self.expand_user_call(items, env, span)? {
            return self.eval(&expanded, env);
        }
        if let Form::Symbol(name) = head.node.strip_meta() {
            if let Some(builtin) = core_head(name, env, self.code_core_env()) {
                if let Some(expanded) = self.expand_destructuring(builtin, args, span)? {
                    return self.eval(&expanded, env);
                }
                match builtin {
                    "quote" => return self.sf_quote(args, span),
                    "if" => return self.sf_if(args, env, span),
                    "do" => return self.sf_do(args, env),
                    "let*" | "let" => return self.sf_let(args, env, span),
                    "fn*" | "fn" => return self.sf_fn(args, env, span),
                    "def" => return self.sf_def(args, env, span),
                    "defonce" => return self.sf_defonce(args, env, span),
                    "defmacro" => return self.sf_defmacro(items, span),
                    "loop*" | "loop" => return self.sf_loop(args, env, span),
                    "recur" => return self.sf_recur(args, env),
                    "ns" => return self.sf_ns(args),
                    "var" => return self.sf_var(args, span),
                    "__cljn-host-setMacro-0" => return self.sf_set_macro(args, env, span),
                    "apply" => return self.sf_apply(args, env, span),
                    "with-out-str" => return self.sf_with_out_str(args, env, span),
                    "set!" => return self.sf_set(args, env, span),
                    "try" => return self.sf_try(args, env, span),
                    "throw" => return self.sf_throw(args, env, span),
                    n if expansion_state::reflective(n) => return self.reflect(n, args, env, span),
                    n if types::FORMS.contains(&n) => return self.type_form(n, args, env, span),
                    "quote*" => return self.sf_quote(args, span),
                    n if self.macros.contains(n) => {
                        let expanded = self.expand_macro(n, args, span)?;
                        return self.eval(&expanded, env);
                    }
                    _ => {}
                }
            }
        }

        // Java interop lowers to compiled-core calls (#1235); ordinary calls
        // evaluate the callee and every argument eagerly.
        if let Some(lowered) = self.lower_interop(items, env, span)? {
            return self.eval(&lowered, env);
        }
        let f = self.eval(head, env)?;
        let mut argv = Vec::with_capacity(args.len());
        for a in args {
            argv.push(self.eval(a, env)?);
        }
        self.invoke(&f, argv, Some(span))
    }

    // -- Special forms ----------------------------------------------------

    /// `(quote form)`: the form as data, without metadata.
    fn sf_quote(&self, args: &[SForm], span: Span) -> E {
        let f = args
            .first()
            .ok_or_else(|| EvalError::at("quote requer 1 argumento", span))?;
        Ok(form_to_value(f))
    }

    /// `(if test then else?)`; a missing else branch yields nil.
    fn sf_if(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        if args.len() < 2 || args.len() > 3 {
            return Err(EvalError::at("if requer test, then e (opcional) else", span).into());
        }
        let test = self.eval(&args[0], env)?;
        if test.is_truthy() {
            self.eval(&args[1], env)
        } else if let Some(else_) = args.get(2) {
            self.eval(else_, env)
        } else {
            Ok(Value::Nil)
        }
    }

    /// `(do body...)`: the last value, or nil.
    fn sf_do(&mut self, args: &[SForm], env: &Option<Rc<Scope>>) -> E {
        let mut last = Value::Nil;
        for a in args {
            last = self.eval(a, env)?;
        }
        Ok(last)
    }

    /// `(let* [name init ...] body...)`: binds each simple symbol in order, then
    /// evaluates the body. Patterns were rewritten by
    /// [`Interp::expand_destructuring`]; one left here is malformed.
    fn sf_let(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let bindings = match args.first().map(|f| &f.node) {
            Some(Form::Vector(b)) => b,
            _ => return Err(EvalError::at("let requer vetor de bindings", span).into()),
        };
        if bindings.len() % 2 != 0 {
            return Err(EvalError::at("let: bindings em pares", span).into());
        }
        let mut scope_env = env.clone();
        for pair in bindings.chunks_exact(2) {
            let name = local_name("let*", &pair[0])?;
            let val = self.eval(&pair[1], &scope_env)?;
            scope_env = Some(Scope::child(scope_env, vec![(name, val)]));
        }
        let mut last = Value::Nil;
        for b in &args[1..] {
            last = self.eval(b, &scope_env)?;
        }
        Ok(last)
    }

    /// `(fn name? [params] body...)` or `(fn name? ([params] body...)...)`: a closure
    /// over `env`.
    fn sf_fn(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        self.make_fn(args, env, span, None)
    }

    /// The closure of the `fn` arguments `args`. A leading name is bound to
    /// the function inside its body; without one, `var_name`, the Var a
    /// `def` stores it in, names it for printing and arity errors only.
    fn make_fn(
        &mut self,
        args: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
        var_name: Option<&str>,
    ) -> E {
        let mut idx = 0;
        let mut local_name = None;
        if let Some(Form::Symbol(n)) = args.first().map(|f| f.node.strip_meta().clone()) {
            local_name = Some(n.name);
            idx = 1;
        }
        let name = local_name.clone().or_else(|| var_name.map(str::to_string));
        let rest = &args[idx..];
        let methods = if rest
            .first()
            .map(|f| matches!(f.node.strip_meta(), Form::Vector(_)))
            .unwrap_or(false)
        {
            // Single arity: (fn [params] body...).
            vec![parse_method(rest, span)?]
        } else {
            // Multiple arities: (fn ([p] b) ([p q] b)).
            let mut ms = Vec::new();
            for m in rest {
                match m.node.strip_meta() {
                    Form::List(items) => ms.push(parse_method(items, m.span)?),
                    _ => {
                        return Err(
                            EvalError::at("fn: método deve ser (params body...)", m.span).into(),
                        )
                    }
                }
            }
            ms
        };
        Ok(Value::Fn(Rc::new(Closure {
            name,
            local_name,
            methods,
            env: env.clone(),
            ns: Some(self.closure_ns()),
        })))
    }

    /// `(def name init?)` or `(def name "doc" init)`: stores the value in the
    /// flat global table and as the root of the namespace's Var, whose
    /// metadata takes the name's metadata and the docstring, and returns the
    /// Var (#1194). Without `init` the value is nil.
    fn sf_def(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let (target, name) = match args.first().map(|f| (f, f.node.strip_meta())) {
            Some((target, Form::Symbol(n))) => (target, n.name.clone()),
            _ => return Err(EvalError::at("def requer um símbolo", span).into()),
        };
        let doc = match args {
            [_, doc, _] => match &doc.node {
                Form::Str(text) => Some(text.as_str()),
                _ => None,
            },
            _ => None,
        };
        let Some(init) = args.get(if args.len() > 2 { 2 } else { 1 }) else {
            // Without an init a new Var stays unbound and a bound one keeps its root.
            return Ok(Value::Var(self.define_var(target, &name, doc)));
        };
        let val = self.eval_def_init(init, env, &name)?;
        let var = self.define_var(target, &name, doc);
        self.store_definition(name, val);
        Ok(Value::Var(var))
    }

    /// The value of the init form of `(def name init)`. An anonymous `fn`
    /// literal, after its destructuring expansion, takes `name` for printing
    /// and arity errors, as the JVM names it after its Var.
    fn eval_def_init(&mut self, init: &SForm, env: &Option<Rc<Scope>>, name: &str) -> E {
        let Some(fn_args) = anonymous_fn_args(init, env, self.code_core_env()) else {
            return self.eval(init, env);
        };
        match self.expand_destructuring("fn", fn_args, init.span)? {
            Some(expanded) => self.eval_def_init(&expanded, env, name),
            None => self.make_fn(fn_args, env, init.span, Some(name)),
        }
    }

    /// `(loop [name init ...] body...)` with simple-symbol bindings; `recur` rebinds
    /// them iteratively, without growing the Rust stack.
    fn sf_loop(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        let bindings = match args.first().map(|f| &f.node) {
            Some(Form::Vector(b)) => b,
            _ => return Err(EvalError::at("loop requer vetor de bindings", span).into()),
        };
        if bindings.len() % 2 != 0 {
            return Err(EvalError::at("loop: bindings em pares", span).into());
        }
        let mut names = Vec::new();
        let mut vals = Vec::new();
        let mut scope_env = env.clone();
        for pair in bindings.chunks_exact(2) {
            let name = local_name("loop*", &pair[0])?;
            let val = self.eval(&pair[1], &scope_env)?;
            scope_env = Some(Scope::child(
                scope_env.clone(),
                vec![(name.clone(), val.clone())],
            ));
            names.push(name);
            vals.push(val);
        }
        let body = &args[1..];
        // INVARIANT: each iteration binds exactly one value per loop name.
        // Recur carries the next value vector instead of using the Rust stack.
        loop {
            let iter_env = Some(Scope::child(
                env.clone(),
                names.iter().cloned().zip(vals.iter().cloned()).collect(),
            ));
            let mut last = Value::Nil;
            let mut recurred = false;
            for b in body {
                match self.eval(b, &iter_env) {
                    Ok(v) => last = v,
                    Err(Control::Recur(new)) => {
                        if new.len() != names.len() {
                            return Err(EvalError::at(
                                format!(
                                    "recur: esperava {} args, recebeu {}",
                                    names.len(),
                                    new.len()
                                ),
                                span,
                            )
                            .into());
                        }
                        vals = new;
                        recurred = true;
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
            if !recurred {
                return Ok(last);
            }
        }
    }

    /// `(recur args...)`: evaluates the arguments and unwinds to the enclosing loop or
    /// function as `Control::Recur`.
    fn sf_recur(&mut self, args: &[SForm], env: &Option<Rc<Scope>>) -> E {
        let mut v = Vec::with_capacity(args.len());
        for a in args {
            v.push(self.eval(a, env)?);
        }
        Err(Control::Recur(v))
    }

    /// `(ns name ...)`: switches the current namespace and its aliases; returns nil.
    fn sf_ns(&mut self, args: &[SForm]) -> E {
        self.enter_namespace(args)?;
        Ok(Value::Nil)
    }

    /// `(apply f args... coll)`: spreads the sequential last argument after the others.
    fn sf_apply(&mut self, args: &[SForm], env: &Option<Rc<Scope>>, span: Span) -> E {
        if args.len() < 2 {
            return Err(EvalError::at("apply requer fn e ao menos um argumento", span).into());
        }
        let f = self.eval(&args[0], env)?;
        let mut argv = Vec::new();
        for a in &args[1..args.len() - 1] {
            argv.push(self.eval(a, env)?);
        }
        let last = self.eval(&args[args.len() - 1], env)?;
        let last = self.realize(last, Some(span))?;
        match seq_items(&last) {
            Some(items) => argv.extend(items),
            None => {
                return Err(
                    EvalError::at("apply: último argumento deve ser uma sequência", span).into(),
                )
            }
        }
        self.invoke(&f, argv, Some(span))
    }

    // -- Invocation -------------------------------------------------------

    /// Invokes a callable bootstrap value without a source call-site.
    ///
    /// # Errors
    ///
    /// Returns an arity, callability, primitive, or body-evaluation failure.
    /// An escaping `recur` is rejected as invalid. The result holds no
    /// unrealized lazy seq: the caller prints it or converts it to a form.
    pub fn invoke_pub(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, EvalError> {
        let value = self
            .invoke(f, args, None)
            .map_err(|c| c.into_error(|| EvalError::new("recur inválido")))?;
        self.realize_value(&value)
    }

    /// Calls `f` with `args`: a native directly, a keyword or collection as a lookup, a closure
    /// by arity with `recur` looping in the selected method. `span` locates errors.
    fn invoke(&mut self, f: &Value, args: Vec<Value>, span: Option<Span>) -> E {
        match f {
            Value::Native(n) => self.call_native_lazily(n, args, span),
            Value::Var(_) => {
                let root =
                    vars::var_value(f).map_err(|msg| Control::Err(EvalError { msg, span }))?;
                self.invoke(&root, args, span)
            }
            Value::Fn(_) if self.stack.exhausted() => Err(stack_guard::overflow(span)),
            Value::Fn(closure) => self.invoke_closure(closure, args, span),
            other => self.invoke_data(other, args, span),
        }
    }

    // -- Rust bootstrap macro expansion (ADR-0004) ------------------------

    /// Expands a bootstrap macro to a form: `defn`, `for`/`doseq`, a core macro
    /// of the shared engine ([`Interp::expand_shared`]) or a multimethod macro;
    /// an unknown name is an error.
    fn expand_macro(&mut self, name: &str, args: &[SForm], span: Span) -> Result<SForm, Control> {
        let sym = |s: &str| Spanned::new(Form::sym(s), span);
        let list = |v: Vec<SForm>| Spanned::new(Form::List(v), span);

        match name {
            "defn" | "defn-" => {
                // (defn name doc? attrs? [params] body...) or multi-arity defn.
                let nm = args
                    .first()
                    .cloned()
                    .ok_or_else(|| Control::Err(EvalError::at("defn requer nome", span)))?;
                let mut rest: Vec<SForm> = args[1..].to_vec();
                // A docstring becomes the Var's `:doc` (#1194); an attribute
                // map is accepted syntactically but not retained.
                let doc = (rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)))
                    .then(|| rest.remove(0));
                if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
                    rest.remove(0);
                }
                // As on the JVM, the function reaches itself through its Var.
                // Core-qualified: a namespace may exclude `fn` (#1296).
                let mut fn_form = vec![clojure_expand::core_symbol("fn", span)];
                fn_form.extend(rest);
                let mut def = vec![sym("def"), nm];
                def.extend(doc);
                def.push(list(fn_form));
                Ok(list(def))
            }
            n if shared_macros::SHARED_MACROS.contains(&n) => self.expand_shared(n, args, span),
            n if protocols::MACROS.contains(&n) => {
                let resolve = |short: &str| self.imported_class(short).map(str::to_owned);
                protocols::expand(n, args, span, &resolve).ok_or_else(|| {
                    Control::Err(EvalError::at(format!("forma malformada: {name}"), span))
                })
            }
            _ => multimethods::expand(name, args, span).ok_or_else(|| {
                Control::Err(EvalError::at(format!("macro desconhecida: {name}"), span))
            }),
        }
    }
}

/// The evaluation error of the first diagnostic of reading the source `name`.
pub(crate) fn read_error(name: &str, diagnostics: clojure_diagnostics::Diagnostics) -> EvalError {
    // INVARIANT: the reader reports at least one diagnostic for a failure.
    let first = diagnostics.items.into_iter().next().unwrap();
    EvalError {
        msg: format!("{}: erro de leitura: {}", name, first.message),
        span: first.span,
    }
}

/// Materializes a sequential bootstrap value for `apply` and rest binding.
///
/// Also reads a queue or native array (#1313); `None` for maps, scalars and
/// functions. Eager and cloned; this interpreter has no lazy sequences.
pub fn seq_items(v: &Value) -> Option<Vec<Value>> {
    match v.unmeta() {
        Value::Nil => Some(vec![]),
        Value::List(l) => Some(l.iter().cloned().collect()),
        Value::Vector(v) => Some(v.to_vec()),
        Value::Set(s) => Some(s.to_vec()),
        Value::Str(s) => Some(
            clojure_value::utf16::unit_chars(s)
                .into_iter()
                .map(Value::Char)
                .collect(),
        ),
        other => primitives::sequence_items(other).map(|items| items.to_vec()),
    }
}

/// The `clojure.core` form, macro or function the operator `name` names, or
/// `None` when it names none, a local of `env` shadows it or the namespace's
/// `(:refer-clojure :exclude …)` in `ns` excludes it, as
/// [`clojure_expand::classify_head`] decides for the analyzer (#1151, #1234).
fn core_head<'n>(
    name: &'n Name,
    env: &Option<Rc<Scope>>,
    ns: &clojure_expand::NsEnv,
) -> Option<&'n str> {
    let local = |n: &str| env.as_ref().is_some_and(|scope| scope.lookup(n).is_some());
    match clojure_expand::classify_head(name, &local, ns) {
        clojure_expand::Head::Local | clojure_expand::Head::Namespace => None,
        _ => clojure_expand::builtin_name(name),
    }
}

/// The arguments of `form` when it is an anonymous `(fn ...)` or `(fn* ...)`
/// literal: a list whose head resolves to the special form and whose first
/// argument is not a name.
fn anonymous_fn_args<'f>(
    form: &'f SForm,
    env: &Option<Rc<Scope>>,
    ns: &clojure_expand::NsEnv,
) -> Option<&'f [SForm]> {
    let Form::List(items) = &form.node else {
        return None;
    };
    let (head, args) = items.split_first()?;
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    let named = matches!(
        args.first().map(|a| a.node.strip_meta()),
        Some(Form::Symbol(_))
    );
    (matches!(core_head(name, env, ns), Some("fn" | "fn*")) && !named).then_some(args)
}

/// The simple symbol a `let*` or `loop*` binding names, or the analyzer's
/// diagnostic for a malformed pattern or a pattern under a star form.
fn local_name(form: &str, binding: &SForm) -> Result<String, Control> {
    match binding.node.strip_meta() {
        Form::Symbol(n) if n.ns.is_none() => Ok(n.name.clone()),
        _ => {
            let diagnostic = clojure_expand::destructure::binding_error(form, binding);
            let at = diagnostic.span.unwrap_or(binding.span);
            Err(EvalError::at(diagnostic.message, at).into())
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/tests/mod.rs"]
mod tests;

// The unit tests share the integration tests' interpreter with the compiled
// tranche, which names this crate `clojure_interp`.
#[cfg(test)]
extern crate self as clojure_interp;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;
