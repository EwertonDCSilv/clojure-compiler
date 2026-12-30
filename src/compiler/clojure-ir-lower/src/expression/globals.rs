//! Lowering of `def` globals, records, and method registration (#504).
//!
//! A global read is a `GlobalRead` that reads state: it is never a constant,
//! since a later `def` or registration may run between two reads. A `def` is
//! a `GlobalDefine` that writes state, in source order, and yields nil. A
//! record is built as on the direct path (ADR-0036): `cljn_record_alloc` with
//! the constant vector of its field keywords, then `cljn_record_set_field` per
//! field. Registering a protocol or multimethod implementation,
//! or a multimethod's dispatch function, is a runtime call that may run any
//! code, so it keeps its order relative to every call around it.

use super::calls::CALL;
use super::primitive::PrimitiveCall;
use super::{Flow, Lowerer};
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

    /// Builds a record of `type_name` from `fields`, evaluated in order
    /// (ADR-0036): `cljn_record_alloc` with the constant vector of the field
    /// keywords, then one `cljn_record_set_field` per field, as on the direct
    /// path.
    pub(super) fn make_record(
        &mut self,
        type_name: &str,
        fields: &[(String, Ast)],
    ) -> Result<Flow, LowerError> {
        let values: Vec<Ast> = fields.iter().map(|(_, value)| value.clone()).collect();
        let Some(values) = self.values(&values)? else {
            return Ok(None);
        };
        let names = fields
            .iter()
            .map(|(name, _)| Ast::Keyword(name.clone()))
            .collect();
        let Some(keys) = self.expression(&Ast::VecLit(names))? else {
            return Ok(None);
        };
        let Some(type_key) = self.expression(&Ast::Keyword(type_name.to_owned()))? else {
            return Ok(None);
        };
        let call = PrimitiveCall {
            prim: Prim::HashMap,
            row: descriptor(Prim::HashMap),
            arguments: &[],
            span: None,
        };
        let record = self.runtime(&call, "cljn_record_alloc", vec![type_key, keys]);
        for (index, value) in values.into_iter().enumerate() {
            let index = self.untagged(index as i64);
            let kind = InstructionKind::RuntimeCall {
                symbol: "cljn_record_set_field".to_owned(),
                arguments: vec![record, index, value],
            };
            // The store neither allocates nor throws (`noalloc none` in
            // abi.tsv); writing state keeps it in order and alive.
            self.builder
                .append_effect(kind, Effects::WRITES_STATE, None);
        }
        Ok(Some(record))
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
