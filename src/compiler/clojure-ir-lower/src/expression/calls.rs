//! Lowering of calls, `apply`, function values, closures, and captures
//! (#501, D47–D48).
//!
//! The callee comes first and the arguments follow from left to right, as in
//! the direct path. Every call goes through the generic tagged entry, a call
//! of a function to itself included (D47): arity and callability stay checked
//! at run time, and the callee builds any rest sequence (D48). A call may run
//! any code, so it declares every effect. A direct call to a compiled-core
//! arity with an inline fast path becomes a `CoreFast` instead (#1455, D65).

use super::{Flow, Lowerer, CONSTANT_CACHE};
use crate::constants::is_constant;
use crate::error::{LowerError, LowerErrorKind};
use clojure_analyzer::{Ast, Callee};
use clojure_ir::{CoreFastOp, Effects, FunctionId, InstructionKind, Representation, ValueId};
use clojure_span::Span;

/// Effects of a call: the callee may run any code.
pub(super) const CALL: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// Effects of a closure construction, which allocates its object.
const CLOSURE: Effects = Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT);

impl Lowerer<'_> {
    /// Lowers a form that produces a value without control flow: a call, a
    /// function value, a closure, a capture, a global access, a record, a
    /// registration, or a literal.
    pub(super) fn value(&mut self, ast: &Ast) -> Result<Flow, LowerError> {
        match ast {
            Ast::Call { callee, args, span } => match callee {
                Callee::Fn(name) => self.direct_call(name, args, *span),
                Callee::Prim(prim) | Callee::ProvenFixnumPrim(prim) => {
                    self.primitive(*prim, args, *span)
                }
            },
            Ast::CallValue { f, args, span } => self.call_value(f, args, *span),
            Ast::Apply {
                f,
                fixed,
                coll,
                span,
            } => self.apply(f, fixed, coll, *span),
            Ast::FnRef(name) => self.function_ref(name),
            Ast::MakeFn {
                lambda,
                captures,
                span,
                ..
            } => self.make_closure(lambda, captures, *span),
            Ast::Capture(index) => self.capture(*index),
            Ast::GlobalRef(index) => Ok(Some(self.global_read(*index))),
            Ast::DefGlobal { index, value, span } => self.global_define(*index, value, *span),
            Ast::MakeRecord { type_name, fields } => self.make_record(type_name, fields),
            Ast::RegisterMethod {
                method_id,
                key,
                impl_fn,
            } => self.register_method(*method_id, key, impl_fn),
            Ast::RegisterMulti {
                method_id,
                dispatch_fn,
            } => self.register_multi(*method_id, dispatch_fn),
            Ast::VecLit(_) | Ast::SetLit(_) | Ast::MapLit(_) if !is_constant(ast) => {
                self.collection_literal(ast)
            }
            _ => Ok(Some(self.literal(ast)?)),
        }
    }

    /// Lowers `items` from left to right; `None` when one leaves the block.
    pub(super) fn values(&mut self, items: &[Ast]) -> Result<Option<Vec<ValueId>>, LowerError> {
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            let Some(value) = self.expression(item)? else {
                return Ok(None);
            };
            values.push(value);
        }
        Ok(Some(values))
    }

    /// The id of the function named `name`.
    fn function_id(&self, name: &str) -> Result<FunctionId, LowerError> {
        self.linkage
            .id(name)
            .ok_or_else(|| self.error(LowerErrorKind::UnknownFunction(name.to_owned())))
    }

    /// Appends an instruction that may run any code.
    fn call_instruction(&mut self, kind: InstructionKind, span: Option<Span>) -> Flow {
        Some(
            self.builder
                .append(kind, Representation::UnknownTagged, CALL, span),
        )
    }

    /// Lowers a direct call of the function named `name`.
    pub(super) fn direct_call(
        &mut self,
        name: &str,
        arguments: &[Ast],
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let callee = self.function_id(name)?;
        let Some(arguments) = self.values(arguments)? else {
            return Ok(None);
        };
        if let Some(op) = CoreFastOp::of(name, arguments.len()) {
            return Ok(Some(self.core_fast(op, callee, arguments, span)));
        }
        let kind = InstructionKind::Call { callee, arguments };
        Ok(self.call_instruction(kind, span))
    }

    /// The `CoreFast` of `op` (#1455, D65): a tagged boolean without effects
    /// for a pure constant test, else a tagged value with every effect of the
    /// call that its slow path makes.
    fn core_fast(
        &mut self,
        op: CoreFastOp,
        callee: FunctionId,
        arguments: Vec<ValueId>,
        span: Option<Span>,
    ) -> ValueId {
        let (representation, effects) = if op.is_pure() {
            (Representation::BooleanImmediate, Effects::none())
        } else {
            (Representation::UnknownTagged, CALL)
        };
        let kind = InstructionKind::CoreFast {
            op,
            callee,
            arguments,
        };
        self.builder.append(kind, representation, effects, span)
    }

    /// Lowers a call of the value of `callee` through the callable ABI.
    pub(super) fn call_value(
        &mut self,
        callee: &Ast,
        arguments: &[Ast],
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let Some(callee) = self.expression(callee)? else {
            return Ok(None);
        };
        let Some(arguments) = self.values(arguments)? else {
            return Ok(None);
        };
        let kind = InstructionKind::CallValue { callee, arguments };
        Ok(self.call_instruction(kind, span))
    }

    /// Lowers `apply`: `callee`, the `fixed` arguments, then the spread
    /// `sequence`.
    pub(super) fn apply(
        &mut self,
        callee: &Ast,
        fixed: &[Ast],
        sequence: &Ast,
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let Some(callee) = self.expression(callee)? else {
            return Ok(None);
        };
        let Some(fixed) = self.values(fixed)? else {
            return Ok(None);
        };
        let Some(sequence) = self.expression(sequence)? else {
            return Ok(None);
        };
        let kind = InstructionKind::Apply {
            callee,
            fixed,
            sequence,
        };
        Ok(self.call_instruction(kind, span))
    }

    /// Lowers the value of the capture-free function named `name`, which the
    /// backend materializes once, like a pool constant.
    pub(super) fn function_ref(&mut self, name: &str) -> Result<Flow, LowerError> {
        let id = self.function_id(name)?;
        Ok(Some(self.builder.append(
            InstructionKind::FunctionRef(id),
            Representation::CallableTagged,
            CONSTANT_CACHE,
            None,
        )))
    }

    /// Lowers a closure of `lambda` over `captures`, evaluated in order, and
    /// records the count that the lambda must declare.
    pub(super) fn make_closure(
        &mut self,
        lambda: &str,
        captures: &[Ast],
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let function = self.function_id(lambda)?;
        let Some(captures) = self.values(captures)? else {
            return Ok(None);
        };
        self.linkage.record_closure(function, captures.len() as u32);
        let kind = InstructionKind::MakeClosure { function, captures };
        Ok(Some(self.builder.append(
            kind,
            Representation::CallableTagged,
            CLOSURE,
            span,
        )))
    }

    /// Lowers a read of capture `index` of the running closure.
    pub(super) fn capture(&mut self, index: u32) -> Result<Flow, LowerError> {
        let Some(closure) = self.closure else {
            return Err(self.error(LowerErrorKind::CaptureOutsideClosure(index)));
        };
        self.captures_read = self.captures_read.max(index + 1);
        Ok(Some(self.builder.append(
            InstructionKind::Capture { closure, index },
            Representation::UnknownTagged,
            Effects::none(),
            None,
        )))
    }
}
