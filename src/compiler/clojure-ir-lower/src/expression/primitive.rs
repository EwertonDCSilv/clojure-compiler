//! Lowering of primitive calls through the catalog (#1435, D50).
//!
//! Every argument is evaluated from left to right, then the operation becomes
//! runtime calls of its row's symbols: a `Runtime` or `ByArity` row calls its
//! symbol, an `Inline` row calls its slow-path symbol (variadic arithmetic
//! folds from the left, as the direct path's slow path does), and a `Sequence`
//! row follows the direct path's call order ([`super::sequences`]). Each call
//! declares the row's effects, which include every symbol's minimum.
//!
//! Checked fixnum arithmetic (#1452, D62) is the exception: `+`, `-`, `*`,
//! `inc`, `dec`, `<`, `<=`, `>`, `>=` and `=` become a checked `Unary` or
//! `Binary`, one per step of a fold, whose fast path the backend emits inline
//! and whose slow path calls the row's symbol, as on the direct path. The
//! instruction keeps the row's effects and result. The other rows with an
//! inline fast path on the direct path (`unchecked-inc`, `quot`, `mod`, `max`,
//! `min`, `count`, two-argument `nth`, `zero?`) become an `InlineCall` the
//! same way (#1456, D66). `get` and three-argument `nth` stay runtime calls,
//! as on the direct path.
//!
//! The three inline type tests without a runtime symbol (`map?`, the
//! persistent-vector test, and the host-object test) become the pure
//! `TypeTest` (#1441), whose type bytes the backend owns.
//!
//! `try` (#503, D52) is the call `cljn_try(body, catch, finally)` over the
//! thunks the analyzer builds, as on the direct path. The thunks are closures
//! of their own IR functions, so the caller does not see the handlers; the
//! call has every effect, which roots the values live across it, and the
//! runtime saves and restores the frame base and roots the thrown value.

use super::{Flow, Lowerer};
use crate::error::{LowerError, LowerErrorKind};
use crate::primitives::{descriptor, Control, FastPath, PrimDescriptor, PrimPath};
use clojure_analyzer::{Ast, HostObjectOp, Prim, QueryOp};
use clojure_ir::{
    BinaryOp, Constant, Effects, InlineOp, InstructionKind, Representation, TypeTestKind, UnaryOp,
    ValueId,
};
use clojure_span::Span;

impl Lowerer<'_> {
    /// Lowers a call of `prim` with `arguments`.
    pub(super) fn primitive(
        &mut self,
        prim: Prim,
        arguments: &[Ast],
        span: Option<Span>,
    ) -> Result<Flow, LowerError> {
        let row = descriptor(prim);
        if !row.arity.accepts(arguments.len()) {
            return Err(self.error(LowerErrorKind::PrimitiveArity {
                primitive: format!("{prim:?}"),
                count: arguments.len(),
            }));
        }
        let Some(values) = self.values(arguments)? else {
            return Ok(None);
        };
        let call = PrimitiveCall {
            prim,
            row,
            arguments,
            span,
        };
        self.primitive_path(&call, values).map(Some)
    }

    /// Lowers `call`, whose arguments are `values`, by its row's path.
    fn primitive_path(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
    ) -> Result<ValueId, LowerError> {
        match call.row.path {
            // `not` is the pure IR negation of truth, which the backend fuses
            // into a branch on a comparison (#1463); `cljn_not` computes the
            // same.
            PrimPath::Runtime(_) if call.prim == Prim::Not && values.len() == 1 => {
                let kind = InstructionKind::Unary {
                    op: UnaryOp::Not,
                    value: values[0],
                };
                let representation = call.row.result.representation();
                Ok(self
                    .builder
                    .append(kind, representation, call.row.effects, call.span))
            }
            PrimPath::Runtime(symbol) => Ok(self.runtime(call, symbol, values)),
            PrimPath::ByArity(choices) => {
                let count = values.len();
                match choices
                    .iter()
                    .find(|(arity, _)| usize::from(*arity) == count)
                {
                    Some((_, symbol)) => Ok(self.runtime(call, symbol, values)),
                    None => Err(call.defect(self, "nenhum símbolo para a aridade")),
                }
            }
            PrimPath::Inline { fast, slow } => self.slow_path(call, fast, slow, values),
            PrimPath::Sequence(_) => self.sequence_call(call, values),
            PrimPath::Control(Control::Try) => Ok(self.runtime(call, "cljn_try", values)),
            PrimPath::Control(Control::Throw) => Err(call.defect(self, "throw fora do terminador")),
        }
    }

    /// Lowers an `Inline` row through its slow-path symbols.
    fn slow_path(
        &mut self,
        call: &PrimitiveCall<'_>,
        fast: FastPath,
        slow: &[&str],
        values: Vec<ValueId>,
    ) -> Result<ValueId, LowerError> {
        let choice = match fast {
            FastPath::FixnumArith if call.prim != Prim::Query(QueryOp::PromotingArith) => {
                return self.fold(call, slow, values);
            }
            // `nth` with a not-found value uses the second symbol.
            FastPath::VectorNth => values.len().saturating_sub(2),
            // `get` with a not-found value, then with a keyword literal key.
            FastPath::KeywordGet => {
                let keyword = matches!(call.arguments.get(1), Some(Ast::Keyword(_)));
                usize::from(values.len() == 3) + 2 * usize::from(keyword)
            }
            FastPath::TypeTest => return self.type_test(call, values),
            _ => 0,
        };
        if let Some(op) = inline_op(call, values.len()) {
            let kind = InstructionKind::InlineCall {
                op,
                arguments: values,
            };
            let representation = call.row.result.representation();
            return Ok(self
                .builder
                .append(kind, representation, call.row.effects, call.span));
        }
        match slow.get(choice) {
            Some(symbol) => Ok(self.scalar(call, symbol, values)),
            None => Err(call.defect(self, "slow path sem símbolo")),
        }
    }

    /// The checked `Unary` or `Binary` of `call` on `values` when its
    /// primitive has one ([`checked_kind`]), else the runtime call of `symbol`.
    fn scalar(&mut self, call: &PrimitiveCall<'_>, symbol: &str, values: Vec<ValueId>) -> ValueId {
        self.scalar_as(call.prim, call, symbol, values)
    }

    /// As [`Self::scalar`], with the checked instruction of `prim` in place
    /// of the call's own primitive.
    fn scalar_as(
        &mut self,
        prim: Prim,
        call: &PrimitiveCall<'_>,
        symbol: &str,
        values: Vec<ValueId>,
    ) -> ValueId {
        match checked_kind(prim, &values) {
            Some(kind) => {
                let representation = call.row.result.representation();
                self.builder
                    .append(kind, representation, call.row.effects, call.span)
            }
            None => self.runtime(call, symbol, values),
        }
    }

    /// Lowers an inline type test without a runtime symbol (#1441) to the
    /// pure `TypeTest` of its one argument.
    fn type_test(
        &mut self,
        call: &PrimitiveCall<'_>,
        values: Vec<ValueId>,
    ) -> Result<ValueId, LowerError> {
        let kind = match call.prim {
            Prim::Query(QueryOp::PersistentVectorP) => TypeTestKind::PersistentVector,
            Prim::HostObject(HostObjectOp::IsHost) => TypeTestKind::HostObject,
            Prim::MapP => TypeTestKind::Map,
            _ => return Err(call.defect(self, "teste de tipo desconhecido")),
        };
        let [value] = values[..] else {
            return Err(call.defect(self, "teste de tipo exige um argumento"));
        };
        let test = InstructionKind::TypeTest { kind, value };
        Ok(self.builder.append(
            test,
            Representation::BooleanImmediate,
            Effects::none(),
            call.span,
        ))
    }

    /// Folds `values` from the left through the binary slow path. One value
    /// is itself, except for `-`, which negates it (see [`NEGATION_SLOW`]).
    fn fold(
        &mut self,
        call: &PrimitiveCall<'_>,
        slow: &[&str],
        values: Vec<ValueId>,
    ) -> Result<ValueId, LowerError> {
        let Some(symbol) = slow.first() else {
            return Err(call.defect(self, "slow path sem símbolo"));
        };
        let mut values = values.into_iter();
        let Some(mut accumulator) = values.next() else {
            return Err(call.defect(self, "aritmética sem operando"));
        };
        if call.prim == Prim::Sub && values.len() == 0 {
            let minus_one = self.constant(Constant::Fixnum(-1), Representation::FixnumTagged);
            let operands = vec![minus_one, accumulator];
            return Ok(self.scalar_as(Prim::Mul, call, NEGATION_SLOW, operands));
        }
        for value in values {
            accumulator = self.scalar(call, symbol, vec![accumulator, value]);
        }
        Ok(accumulator)
    }

    /// Calls `symbol` on `arguments` with the row's effects and result fact.
    pub(super) fn runtime(
        &mut self,
        call: &PrimitiveCall<'_>,
        symbol: &str,
        arguments: Vec<ValueId>,
    ) -> ValueId {
        let representation = call.row.result.representation();
        self.runtime_value(call, symbol, arguments, representation)
    }

    /// Calls `symbol` on `arguments` with the row's effects; its result has
    /// `representation`.
    pub(super) fn runtime_value(
        &mut self,
        call: &PrimitiveCall<'_>,
        symbol: &str,
        arguments: Vec<ValueId>,
        representation: Representation,
    ) -> ValueId {
        let kind = InstructionKind::RuntimeCall {
            symbol: symbol.to_owned(),
            arguments,
        };
        self.builder
            .append(kind, representation, call.row.effects, call.span)
    }

    /// Calls the `void` runtime function `symbol` on `arguments`.
    pub(super) fn runtime_effect(
        &mut self,
        call: &PrimitiveCall<'_>,
        symbol: &str,
        arguments: Vec<ValueId>,
    ) {
        let kind = InstructionKind::RuntimeCall {
            symbol: symbol.to_owned(),
            arguments,
        };
        self.builder
            .append_effect(kind, call.row.effects, call.span);
    }

    /// Produces `constant` with `representation`: a tagged immediate, or an
    /// untagged count, index, or flag word for a runtime parameter.
    pub(super) fn constant(
        &mut self,
        constant: Constant,
        representation: Representation,
    ) -> ValueId {
        self.builder.append(
            InstructionKind::Constant(constant),
            representation,
            Effects::none(),
            None,
        )
    }
}

/// One primitive call being lowered: the operation, its catalog row, its
/// argument expressions, and its source span.
pub(super) struct PrimitiveCall<'a> {
    /// The operation.
    pub(super) prim: Prim,
    /// Its catalog row.
    pub(super) row: PrimDescriptor,
    /// The argument expressions, for choices that depend on a literal.
    pub(super) arguments: &'a [Ast],
    /// The call's source form.
    pub(super) span: Option<Span>,
}

impl PrimitiveCall<'_> {
    /// A lowering defect of this call: its row and its lowering disagree.
    pub(super) fn defect(&self, lowerer: &Lowerer<'_>, reason: &str) -> LowerError {
        lowerer.error(LowerErrorKind::Invalid(format!(
            "{:?}: {reason}",
            self.prim
        )))
    }
}

/// The slow path of `(- x)`, lowered as `(* -1 x)` (#1506): the JVM's
/// `Numbers.minus(x)` is `-x`, and `-1 * x` is `-x` for every number, where
/// `0 - x` is not for a double: it gives `0.0` for `(- 0.0)`, not `-0.0`.
/// A fixnum keeps the checked overflow of `Long/MIN_VALUE`, and a ratio, a
/// BigInt or a BigDecimal its exact type and scale.
const NEGATION_SLOW: &str = "cljn_mul";

/// The checked scalar instruction of `prim` on `values` (#1452): `inc` and
/// `dec` of one value, and the arithmetic, comparison, and `=` of two. The
/// backend's slow path of each calls the same symbol as the catalog row
/// (`cljn_add`, `cljn_inc`, `cljn_lt`, `cljn_eq`, …). `None` for any other
/// primitive or argument count, including `unchecked-inc`, whose slow path
/// wraps instead of promoting.
fn checked_kind(prim: Prim, values: &[ValueId]) -> Option<InstructionKind> {
    let unary = |op| match values {
        [value] => Some(InstructionKind::Unary { op, value: *value }),
        _ => None,
    };
    let binary = |op| match values {
        [left, right] => Some(InstructionKind::Binary {
            op,
            left: *left,
            right: *right,
        }),
        _ => None,
    };
    match prim {
        Prim::Inc => unary(UnaryOp::Inc),
        Prim::Dec => unary(UnaryOp::Dec),
        Prim::Add => binary(BinaryOp::Add),
        Prim::Sub => binary(BinaryOp::Sub),
        Prim::Mul => binary(BinaryOp::Mul),
        Prim::Lt => binary(BinaryOp::LessThan),
        Prim::Le => binary(BinaryOp::LessThanOrEqual),
        Prim::Gt => binary(BinaryOp::GreaterThan),
        Prim::Ge => binary(BinaryOp::GreaterThanOrEqual),
        Prim::Eq => binary(BinaryOp::Equal),
        _ => None,
    }
}

/// The inline primitive of `call` with `count` arguments (#1456, D66):
/// `unchecked-inc`, `quot` and `mod` (by a power-of-two literal when the
/// divisor is one), `max`, `min`, `count`, two-argument `nth`, and `zero?`.
/// `None` for any other primitive or count, which stays a runtime call.
fn inline_op(call: &PrimitiveCall<'_>, count: usize) -> Option<InlineOp> {
    let divisor = || match call.arguments.get(1) {
        Some(Ast::Int(divisor)) => Some(*divisor),
        _ => None,
    };
    let op = match call.prim {
        Prim::UncheckedInc => InlineOp::UncheckedInc,
        Prim::Quot => InlineOp::division(true, divisor()),
        Prim::Mod => InlineOp::division(false, divisor()),
        Prim::Max => InlineOp::Max,
        Prim::Min => InlineOp::Min,
        Prim::Count => InlineOp::Count,
        Prim::Nth => InlineOp::Nth,
        Prim::Query(QueryOp::ZeroP) => InlineOp::IsZero,
        _ => return None,
    };
    (op.arity() == count).then_some(op)
}
