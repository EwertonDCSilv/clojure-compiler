//! Call sequences of the `Sequence` primitives and of computed collection
//! literals (#1435), in the direct path's order. Every argument is already
//! evaluated, as the direct path spills them all before the first call.
//!
//! A vector of at most [`VECTOR_OF_MAX`] items is one `VectorOf` (#1458),
//! whose final lowering spills the items into the shadow stack for
//! `cljn_vec_of`, as the direct path does; a longer one builds through one
//! transient. Untagged counts, indexes, and flag words are `FixnumUnboxed`
//! constants.

use super::primitive::PrimitiveCall;
use super::{Flow, Lowerer};
use crate::collection_flags::{map_flags, set_flags, Duplicates, MapKind};
use crate::error::LowerError;
use crate::primitives::descriptor;
use clojure_analyzer::{Ast, Prim};
use clojure_ir::{Constant, InstructionKind, Representation, ValueId, VECTOR_OF_MAX};

impl Lowerer<'_> {
    /// Lowers a `Sequence` row whose arguments are `values`.
    pub(super) fn sequence_call(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
    ) -> Result<ValueId, LowerError> {
        Ok(match call.prim {
            Prim::Println | Prim::Print | Prim::Pr | Prim::Prn => self.print(call, values),
            Prim::Str => self.concatenate(call, values),
            Prim::List => self.list(call, values),
            Prim::Assoc => self.assoc(call, values),
            Prim::Vector => self.vector(call, values),
            Prim::HashSet => self.hash_set(call, values, Duplicates::LastWins),
            Prim::HashMap => self.hash_map(call, values, MapKind::Hash, Duplicates::LastWins),
            Prim::SortedSet => self.sorted(call, values, "cljn_sorted_set_empty", 1),
            Prim::SortedMap => self.sorted(call, values, "cljn_sorted_map_empty", 2),
            _ => return Err(call.defect(self, "sequência sem lowering")),
        })
    }

    /// Lowers a vector, set, or map literal with a computed item: the items
    /// from left to right, then the construction of `hash-set` or
    /// `hash-map`, except that a repeated key throws.
    pub(super) fn collection_literal(&mut self, ast: &Ast) -> Result<Flow, LowerError> {
        let (prim, items): (Prim, Vec<Ast>) = match ast {
            Ast::VecLit(items) => (Prim::Vector, items.clone()),
            Ast::SetLit(items) => (Prim::HashSet, items.clone()),
            Ast::MapLit(pairs) => (
                Prim::HashMap,
                pairs
                    .iter()
                    .flat_map(|(k, v)| [k.clone(), v.clone()])
                    .collect(),
            ),
            _ => return Ok(None),
        };
        let Some(values) = self.values(&items)? else {
            return Ok(None);
        };
        let call = PrimitiveCall {
            prim,
            row: descriptor(prim),
            arguments: &items,
            span: None,
        };
        Ok(Some(match prim {
            Prim::Vector => self.vector(&call, values),
            Prim::HashSet => self.hash_set(&call, values, Duplicates::Throw),
            _ => self.hash_map(&call, values, MapKind::Literal, Duplicates::Throw),
        }))
    }

    /// `print`, `println`, `pr`, `prn`: a readable form checks `*out*` first,
    /// values are separated by one space, and the result is nil.
    fn print(&mut self, call: &PrimitiveCall<'_>, values: Vec<ValueId>) -> ValueId {
        let readable = matches!(call.prim, Prim::Pr | Prim::Prn);
        if readable {
            self.runtime_effect(call, "cljn_out_check", Vec::new());
        }
        let print = if readable { "cljn_pr" } else { "cljn_print" };
        for (index, value) in values.into_iter().enumerate() {
            if index > 0 {
                self.runtime_effect(call, "cljn_print_space", Vec::new());
            }
            self.runtime_effect(call, print, vec![value]);
        }
        match call.prim {
            Prim::Println => self.runtime_effect(call, "cljn_print_newline", Vec::new()),
            Prim::Prn => self.runtime_effect(call, "cljn_out_newline", Vec::new()),
            _ => {}
        }
        self.constant(Constant::Nil, Representation::NilImmediate)
    }

    /// `str`: each value to a string, concatenated from the left; `(str)`
    /// converts nil, and three values ending in a string literal concatenate
    /// at once.
    fn concatenate(&mut self, call: &PrimitiveCall<'_>, values: Vec<ValueId>) -> ValueId {
        if values.is_empty() {
            let nil = self.constant(Constant::Nil, Representation::NilImmediate);
            return self.runtime(call, "cljn_to_str", vec![nil]);
        }
        // INVARIANT: `values` is not empty, so `strings[0]` exists.
        let strings: Vec<ValueId> = values
            .into_iter()
            .map(|value| self.temporary(call, "cljn_to_str", vec![value]))
            .collect();
        if let ([_, _, _], [_, _, Ast::Str(_)]) = (strings.as_slice(), call.arguments) {
            return self.runtime(call, "cljn_str_concat3", strings);
        }
        let mut accumulator = strings[0];
        for string in &strings[1..] {
            accumulator = self.runtime(call, "cljn_str_concat", vec![accumulator, *string]);
        }
        accumulator
    }

    /// `list`: conses the values onto the empty list from the last.
    fn list(&mut self, call: &PrimitiveCall<'_>, values: Vec<ValueId>) -> ValueId {
        let mut accumulator = self.temporary(call, "cljn_empty", Vec::new());
        for value in values.into_iter().rev() {
            accumulator = self.runtime(call, "cljn_cons", vec![value, accumulator]);
        }
        accumulator
    }

    /// `assoc`: associates each key/value pair into the first value in turn.
    fn assoc(&mut self, call: &PrimitiveCall<'_>, values: Vec<ValueId>) -> ValueId {
        // INVARIANT: the row's arity (odd, at least 3) was checked.
        let mut accumulator = values[0];
        for pair in values[1..].chunks_exact(2) {
            accumulator = self.runtime(call, "cljn_assoc", vec![accumulator, pair[0], pair[1]]);
        }
        accumulator
    }

    /// A vector of `values`: the empty vector, one `VectorOf` when they fit
    /// the tail node, or one transient conjoined in order and made persistent.
    fn vector(&mut self, call: &PrimitiveCall<'_>, values: Vec<ValueId>) -> ValueId {
        if !values.is_empty() && values.len() <= VECTOR_OF_MAX {
            let kind = InstructionKind::VectorOf { items: values };
            let representation = call.row.result.representation();
            return self
                .builder
                .append(kind, representation, call.row.effects, call.span);
        }
        let empty = self.temporary(call, "cljn_vec_empty", Vec::new());
        if values.is_empty() {
            return empty;
        }
        let transient = self.temporary(call, "cljn_transient", vec![empty]);
        for value in values {
            // `conj!` returns its receiver, which stays the transient.
            self.temporary(call, "cljn_conj_bang", vec![transient, value]);
        }
        self.runtime(call, "cljn_persistent_bang", vec![transient])
    }

    /// A hash set of `values`, finished by the uniqueness pass.
    fn hash_set(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
        duplicates: Duplicates,
    ) -> ValueId {
        let count = self.untagged(values.len() as i64);
        let set = self.temporary(call, "cljn_set_alloc", vec![count]);
        for value in values {
            self.runtime_effect(call, "cljn_set_push", vec![set, value]);
        }
        let flags = self.untagged(set_flags(duplicates, call.arguments));
        self.runtime(call, "cljn_set_unique", vec![set, flags])
    }

    /// A map of the alternating keys and values of `values`, finished by the
    /// uniqueness pass when its keys need one.
    pub(super) fn hash_map(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
        kind: MapKind,
        duplicates: Duplicates,
    ) -> ValueId {
        let count = self.untagged((values.len() / 2) as i64);
        let map = self.temporary(call, "cljn_map_alloc", vec![count]);
        for (index, pair) in values.chunks_exact(2).enumerate() {
            let index = self.untagged(index as i64);
            self.runtime_effect(call, "cljn_map_init", vec![map, index, pair[0], pair[1]]);
        }
        let keys: Vec<&Ast> = call.arguments.iter().step_by(2).collect();
        match map_flags(kind, duplicates, &keys) {
            Some(flags) => {
                let flags = self.untagged(flags);
                self.runtime(call, "cljn_map_unique", vec![map, flags])
            }
            None => map,
        }
    }

    /// A sorted set (`width` 1, through `conj`) or sorted map (`width` 2,
    /// through `cljn_sorted_assoc`) from the empty tree that `empty` builds.
    fn sorted(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
        empty: &str,
        width: usize,
    ) -> ValueId {
        let symbol = if width == 1 {
            "cljn_conj"
        } else {
            "cljn_sorted_assoc"
        };
        let mut accumulator = self.runtime(call, empty, Vec::new());
        for item in values.chunks_exact(width) {
            let mut arguments = vec![accumulator];
            arguments.extend_from_slice(item);
            accumulator = self.runtime(call, symbol, arguments);
        }
        accumulator
    }

    /// An intermediate value of a sequence, whose result fact is unknown.
    fn temporary(
        &mut self,
        call: &PrimitiveCall<'_>,
        symbol: &str,
        arguments: Vec<ValueId>,
    ) -> ValueId {
        self.runtime_value(call, symbol, arguments, Representation::UnknownTagged)
    }

    /// An untagged count, index, or flag word passed to the runtime.
    pub(super) fn untagged(&mut self, value: i64) -> ValueId {
        self.constant(Constant::Fixnum(value), Representation::FixnumUnboxed)
    }
}
