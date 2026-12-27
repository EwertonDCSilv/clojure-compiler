//! Bootstrap namespace introspection over the live Var registry (#1394).

use crate::{EvalError, Interp, E};
use clojure_span::Span;
use clojure_syntax::Name;
use clojure_value::{NativeFn, PMap, Value};
use std::collections::BTreeSet;

const NAMES: [&str; 5] = [
    "ns-interns",
    "ns-publics",
    "ns-refers",
    "ns-map",
    "ns-unmap",
];

/// Makes the namespace queries available as first-class functions. Their
/// calls are completed by the interpreter, which owns the Var registry.
pub(super) fn install(it: &mut Interp) {
    for name in NAMES {
        let native = NativeFn::new(name, move |_| Err(format!("{name} requer um namespace")));
        it.define(name, Value::Native(native));
    }
}

impl Interp {
    /// Handles namespace queries requiring access to the live Var registry.
    /// Returns None for an unrelated native.
    pub(crate) fn namespace_query(
        &mut self,
        name: &str,
        args: &[Value],
        span: Option<Span>,
    ) -> Option<E> {
        if !NAMES.contains(&name) {
            return None;
        }
        let result = match name {
            "ns-unmap" => self.remove_namespace_member(args, span),
            _ => self.namespace_members(name, args, span),
        };
        Some(result)
    }

    /// Reads each interned Var once. Unbound Vars remain in the result and
    /// the publicly exposed map omits Vars with truthy :private metadata.
    fn namespace_members(&mut self, name: &str, args: &[Value], span: Option<Span>) -> E {
        let [namespace] = args else {
            return Err(EvalError {
                msg: format!("{name} requer um namespace"),
                span,
            }
            .into());
        };
        let namespace = self.namespace_designator(namespace, name, span)?;
        let mappings = match name {
            "ns-interns" => self.interned_members(&namespace, false),
            "ns-publics" => self.interned_members(&namespace, true),
            "ns-refers" => self.referred_members(&namespace),
            _ => self.namespace_mappings(&namespace),
        };
        Ok(Value::Map(mappings))
    }

    /// Resolves a namespace object or the symbol of an existing namespace.
    fn namespace_designator(
        &self,
        value: &Value,
        name: &str,
        span: Option<Span>,
    ) -> Result<std::rc::Rc<str>, EvalError> {
        match value.unmeta() {
            Value::Namespace(namespace) => Ok(namespace.name.clone()),
            Value::Symbol(symbol) if self.known_namespace(&symbol.name) => {
                Ok(symbol.name.clone().into())
            }
            Value::Symbol(symbol) => Err(EvalError {
                msg: format!("No namespace: {symbol} found"),
                span,
            }),
            _ => Err(EvalError {
                msg: format!("{name} requer um namespace existente"),
                span,
            }),
        }
    }

    /// Removes the mapping while retaining the root of any Var already held
    /// by the caller. Resolution uses the updated namespace on its next call.
    fn remove_namespace_member(&mut self, args: &[Value], span: Option<Span>) -> E {
        let [namespace, Value::Symbol(symbol)] = args else {
            return Err(EvalError {
                msg: "ns-unmap requer namespace e símbolo".into(),
                span,
            }
            .into());
        };
        let namespace = self.namespace_designator(namespace, "ns-unmap", span)?;
        let qualified = format!("{namespace}/{}", symbol.name);
        let previous = self.globals.remove(&qualified);
        if namespace.as_ref() == self.current_ns && previous.is_some() {
            self.globals.remove(&symbol.name);
        }
        self.vars.vars.remove(&qualified);
        if let Some(previous) = self.user_macros.remove(&qualified) {
            if self
                .user_macros
                .get(&symbol.name)
                .is_some_and(|current| crate::primitives::identical(current, &previous))
            {
                self.user_macros.remove(&symbol.name);
            }
        }
        self.unmap_referral(&namespace, &symbol.name);
        Ok(Value::Nil)
    }

    /// The qualified entries of one namespace, retaining unbound Vars.
    fn interned_members(&mut self, namespace: &str, public_only: bool) -> PMap {
        let prefix = format!("{namespace}/");
        let names: BTreeSet<_> = self
            .globals
            .keys()
            .chain(self.vars.vars.keys())
            .filter_map(|key| key.strip_prefix(&prefix).map(str::to_owned))
            .collect();
        let private = Value::keyword(Name::simple("private"));
        let entries = names.into_iter().filter_map(|member| {
            let var = self.intern_var(namespace, &member);
            let is_private = crate::primitives::get(&var.meta.borrow(), &private).is_truthy();
            (!public_only || !is_private)
                .then(|| (Value::symbol(Name::simple(member)), Value::Var(var)))
        });
        PMap::from_pairs(entries.collect())
    }

    /// The current visible mappings to Vars owned by another namespace.
    fn referred_members(&mut self, namespace: &str) -> PMap {
        let referrals = self.referrals_of(namespace);
        let names: BTreeSet<_> = self
            .globals
            .keys()
            .chain(self.vars.vars.keys())
            .filter_map(|key| {
                let (owner, member) = key.split_once('/')?;
                (owner == super::CORE_NS || referrals.is_some_and(|r| r.refers_wholesale(owner)))
                    .then_some(member)
            })
            .chain(
                referrals
                    .into_iter()
                    .flat_map(|r| r.explicit_names().map(String::as_str)),
            )
            .map(str::to_owned)
            .collect();
        let entries = names.into_iter().filter_map(|member| {
            let symbol = Name::simple(member);
            let var = self.resolve_var_in(namespace, &symbol)?;
            (var.namespace.name.as_ref() != namespace)
                .then(|| (Value::symbol(symbol), Value::Var(var)))
        });
        PMap::from_pairs(entries.collect())
    }

    /// Imported classes, referred Vars, and interned Vars in shadowing order.
    fn namespace_mappings(&mut self, namespace: &str) -> PMap {
        let referrals = self.referrals_of(namespace);
        let default_classes = clojure_expand::host_classes::registry().filter_map(|class| {
            let short = class.name.strip_prefix("java.lang.")?;
            (!short.contains('.') && !referrals.is_some_and(|r| r.unmapped.contains(short)))
                .then_some((short, class.name))
        });
        let imports = referrals
            .into_iter()
            .flat_map(|r| &r.imports)
            .map(|(short, class)| (short.as_str(), class.as_str()));
        let mut mappings = PMap::default();
        for (short, name) in default_classes.chain(imports) {
            mappings = mappings.assoc(
                Value::symbol(Name::simple(short)),
                Value::symbol(Name::simple(name)),
            );
        }
        for vars in [
            self.referred_members(namespace),
            self.interned_members(namespace, false),
        ] {
            for (name, var) in vars.iter() {
                mappings = mappings.assoc(name.clone(), var.clone());
            }
        }
        mappings
    }
}
