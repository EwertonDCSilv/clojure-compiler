//! Lowering of `def` globals, records, and method registration (#504).
//!
//! A global read is a `GlobalRead` that reads state: it is never a constant,
//! since a later `def` or registration may run between two reads. A `def` is
//! a `GlobalDefine` that writes state, in source order, and yields nil. A
//! record builds its field map as the direct path does (an array map in
//! declaration order, a repeated field keeping its last value) and then
//! `cljn_make_record`. Registering a protocol or multimethod implementation,
//! or a multimethod's dispatch function, is a runtime call that may run any
//! code, so it keeps its order relative to every call around it.

use super::calls::CALL;
use super::primitive::PrimitiveCall;
use super::{Flow, Lowerer};
use crate::collection_flags::{Duplicates, MapKind};
use crate::error::LowerError;
use crate::primitives::descriptor;
use clojure_analyzer::{Ast, Prim};
use clojure_ir::{Constant, Effects, GlobalId, InstructionKind, Representation, ValueId};
use clojure_span::Span;

impl Lowerer<'_> {
    /// Reads global `index`.
    pub(super) fn global_read(&mut self, index: u32) -> ValueId {
        self.builder.append(
            InstructionKind::GlobalRead(GlobalId(index)),
            Representation::UnknownTagged,
            Effects::READS_STATE,
            None,
        )
    }

    /// Initializes global `index` with `value`; the form yields nil.
    pub(super) fn global_define(
        &mut self,
        index: u32,
        value: &Ast,
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let Some(value) = self.expression(value)? else {
            return Ok(None);
        };
        let kind = InstructionKind::GlobalDefine {
            global: GlobalId(index),
            value,
        };
        self.builder
            .append_effect(kind, Effects::WRITES_STATE, span);
        Ok(Some(self.nil()))
    }

    /// Builds a record of `type_name` from `fields`, evaluated in order.
    pub(super) fn make_record(
        &mut self,
        type_name: &str,
        fields: &[(String, Ast)],
    ) -> Result<Flow, LowerError> {
        let pairs: Vec<Ast> = fields
            .iter()
            .flat_map(|(name, value)| [Ast::Keyword(name.clone()), value.clone()])
            .collect();
        // The field map is a `hash-map` call with the record's layout.
        let call = PrimitiveCall {
            prim: Prim::HashMap,
            row: descriptor(Prim::HashMap),
            arguments: &pairs,
            span: None,
        };
        let Some(values) = self.values(&pairs)? else {
            return Ok(None);
        };
        let map = self.hash_map(&call, values, MapKind::Fields, Duplicates::LastWins);
        let type_key = self.expression(&Ast::Keyword(type_name.to_owned()))?;
        let Some(type_key) = type_key else {
            return Ok(None);
        };
        Ok(Some(self.runtime(
            &call,
            "cljn_make_record",
            vec![type_key, map],
        )))
    }

    /// Registers `implementation` for `key` of method `method_id`; yields nil.
    pub(super) fn register_method(
        &mut self,
        method_id: i64,
        key: &Ast,
        implementation: &Ast,
    ) -> Result<Flow, LowerError> {
        let Some(values) = self.lower_pair(key, implementation)? else {
            return Ok(None);
        };
        let method = self.untagged(method_id);
        self.registration("cljn_register_method", vec![method, values.0, values.1]);
        Ok(Some(self.nil()))
    }

    /// Registers `dispatch` as the dispatch function of multimethod
    /// `method_id`; yields nil.
    pub(super) fn register_multi(
        &mut self,
        method_id: i64,
        dispatch: &Ast,
    ) -> Result<Flow, LowerError> {
        let Some(dispatch) = self.expression(dispatch)? else {
            return Ok(None);
        };
        let method = self.untagged(method_id);
        self.registration("cljn_multi_register", vec![method, dispatch]);
        Ok(Some(self.nil()))
    }

    /// Lowers `first` then `second`; `None` when one leaves the block.
    fn lower_pair(
        &mut self,
        first: &Ast,
        second: &Ast,
    ) -> Result<Option<(ValueId, ValueId)>, LowerError> {
        let Some(first) = self.expression(first)? else {
            return Ok(None);
        };
        Ok(self.expression(second)?.map(|second| (first, second)))
    }

    /// Calls the `void` registration function `symbol`, which may run any code.
    fn registration(&mut self, symbol: &str, arguments: Vec<ValueId>) {
        let kind = InstructionKind::RuntimeCall {
            symbol: symbol.to_owned(),
            arguments,
        };
        self.builder.append_effect(kind, CALL, None);
    }

    /// The nil immediate.
    fn nil(&mut self) -> ValueId {
        self.constant(Constant::Nil, Representation::NilImmediate)
    }
}
