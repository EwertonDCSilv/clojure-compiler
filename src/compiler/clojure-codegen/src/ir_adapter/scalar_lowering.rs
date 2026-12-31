//! Pure scalar constant folding through `clojure-ir`: lowers a self-contained
//! scalar expression (fixnum/boolean/nil literals and arithmetic/comparison
//! primitives over them) into a one-block IR function, runs the verified
//! local optimization profile, and reads back a proven constant when the
//! whole expression folded to one. Any expression `lower_scalar` cannot
//! represent is left untouched by the caller.

use clojure_analyzer::{Ast, Callee, Prim};
use clojure_diagnostics::Diagnostic;
use clojure_ir::{
    run_safe_pipeline, verify_runtime_calls, BinaryOp, Constant, Effects, FunctionBuilder,
    InstructionKind, Representation, Terminator, UnaryOp, ValueId,
};
use clojure_span::Span;

use super::dump::IrDump;
use crate::runtime_abi::AbiRuntimeTable;

/// Constant-folds pure scalar islands and, when a dump is attached, records
/// each island lowered from a primitive call.
pub(crate) struct ScalarFolder<'a> {
    /// The dump and the `;;` context header of the code being folded; `None`
    /// folds without recording.
    dump: Option<(&'a mut IrDump, String)>,
}

/// Constant-folds `ast` without a dump, as [`ScalarFolder::fold`].
#[cfg(test)]
pub(crate) fn optimize_ast(ast: Ast) -> Result<Ast, Diagnostic> {
    ScalarFolder::new(None, String::new()).fold(ast)
}

impl<'a> ScalarFolder<'a> {
    /// A folder recording into `dump`, if any, under the `context` header
    /// (`function user__f method 0`, `main`).
    pub(crate) fn new(dump: Option<&'a mut IrDump>, context: String) -> Self {
        Self {
            dump: dump.map(|dump| (dump, context)),
        }
    }

    /// Constant-folds every pure scalar sub-expression of `ast` and returns the
    /// rewritten tree.
    ///
    /// The traversal visits every variant. A sub-expression that `lower_scalar` can
    /// represent is folded with `fold_scalar`; everything else is rebuilt
    /// unchanged around its optimized children.
    ///
    /// # Errors
    ///
    /// Returns `E0120` if the optimization IR fails verification, which indicates a
    /// compiler bug.
    pub(crate) fn fold(&mut self, ast: Ast) -> Result<Ast, Diagnostic> {
        let rebuilt = match ast {
            Ast::VecLit(items) => Ast::VecLit(self.fold_many(items)?),
            Ast::SetLit(items) => Ast::SetLit(self.fold_many(items)?),
            Ast::MapLit(pairs) => Ast::MapLit(
                pairs
                    .into_iter()
                    .map(|(key, value)| Ok((self.fold(key)?, self.fold(value)?)))
                    .collect::<Result<_, Diagnostic>>()?,
            ),
            Ast::DefGlobal { index, value, span } => {
                Ast::def_global(index, self.fold(*value)?, span)
            }
            Ast::MakeFn {
                lambda,
                arity,
                captures,
                span,
            } => Ast::make_fn(lambda, arity, self.fold_many(captures)?, span),
            Ast::If(test, then, otherwise) => {
                let test = self.fold(*test)?;
                let then = self.fold(*then)?;
                let otherwise = self.fold(*otherwise)?;
                match test {
                    Ast::Bool(true) | Ast::Int(_) => then,
                    Ast::Bool(false) | Ast::Nil => otherwise,
                    test => Ast::If(Box::new(test), Box::new(then), Box::new(otherwise)),
                }
            }
            Ast::Do(expressions) => Ast::Do(self.fold_many(expressions)?),
            Ast::Let { slots, body } => Ast::Let {
                slots: slots
                    .into_iter()
                    .map(|(slot, value)| Ok((slot, self.fold(value)?)))
                    .collect::<Result<_, Diagnostic>>()?,
                body: Box::new(self.fold(*body)?),
            },
            Ast::Loop { slots, body } => Ast::Loop {
                slots: slots
                    .into_iter()
                    .map(|(slot, value)| Ok((slot, self.fold(value)?)))
                    .collect::<Result<_, Diagnostic>>()?,
                body: Box::new(self.fold(*body)?),
            },
            Ast::Recur(arguments) => Ast::Recur(self.fold_many(arguments)?),
            Ast::Call { callee, args, span } => Ast::call(callee, self.fold_many(args)?, span),
            Ast::CallValue { f, args, span } => {
                Ast::call_value(self.fold(*f)?, self.fold_many(args)?, span)
            }
            Ast::Apply {
                f,
                fixed,
                coll,
                span,
            } => {
                let f = self.fold(*f)?;
                Ast::apply(f, self.fold_many(fixed)?, self.fold(*coll)?, span)
            }
            Ast::MakeRecord { type_name, fields } => Ast::MakeRecord {
                type_name,
                fields: fields
                    .into_iter()
                    .map(|(name, value)| Ok((name, self.fold(value)?)))
                    .collect::<Result<_, Diagnostic>>()?,
            },
            Ast::RegisterMethod {
                method_id,
                key,
                impl_fn,
            } => Ast::RegisterMethod {
                method_id,
                key: Box::new(self.fold(*key)?),
                impl_fn: Box::new(self.fold(*impl_fn)?),
            },
            Ast::RegisterMulti {
                method_id,
                dispatch_fn,
            } => Ast::RegisterMulti {
                method_id,
                dispatch_fn: Box::new(self.fold(*dispatch_fn)?),
            },
            scalar => scalar,
        };
        self.fold_scalar(rebuilt)
    }

    /// Applies [`Self::fold`] to each expression, stopping at the first error.
    fn fold_many(&mut self, expressions: Vec<Ast>) -> Result<Vec<Ast>, Diagnostic> {
        expressions
            .into_iter()
            .map(|expression| self.fold(expression))
            .collect()
    }

    /// Lowers one scalar expression into a single-block IR function, runs the
    /// verified safe pipeline, and replaces the expression with a literal when the
    /// returned value folded to a constant. Otherwise the original expression is
    /// kept.
    fn fold_scalar(&mut self, ast: Ast) -> Result<Ast, Diagnostic> {
        let mut builder = FunctionBuilder::new("scalar");
        let Some(result) = lower_scalar(&ast, &mut builder) else {
            return Ok(ast);
        };
        builder.set_span(call_span(&ast));
        builder.terminate(Terminator::Return(result));
        let mut function = builder.finish();
        let outcome = match self.dump.as_mut().filter(|_| !is_literal(&ast)) {
            Some((dump, context)) => dump.run_pipeline(context, &mut function),
            None => run_safe_pipeline(&mut function),
        }
        .and_then(|_| verify_runtime_calls(&function, AbiRuntimeTable::shared()));
        outcome.map_err(|error| {
            Diagnostic::error("E0120", format!("IR de otimização inválida: {error}"))
        })?;
        let Terminator::Return(result) = function.blocks[0].terminator else {
            return Ok(ast);
        };
        let constant = function.blocks[0]
            .instructions
            .iter()
            .find_map(
                |instruction| match (instruction.result, &instruction.kind) {
                    (Some(value), InstructionKind::Constant(constant)) if value == result => {
                        Some(constant)
                    }
                    _ => None,
                },
            );
        Ok(match constant {
            Some(Constant::Fixnum(value)) => Ast::Int(*value),
            Some(Constant::Boolean(value)) => Ast::Bool(*value),
            Some(Constant::Nil) => Ast::Nil,
            Some(Constant::Double(bits)) => Ast::Float(f64::from_bits(*bits)),
            None => ast,
        })
    }
}

/// The span of `ast` when it is a call, the span of an island's function.
fn call_span(ast: &Ast) -> Option<Span> {
    match ast {
        Ast::Call { span, .. } => *span,
        _ => None,
    }
}

/// Whether `ast` is a literal, an island no pass can change.
fn is_literal(ast: &Ast) -> bool {
    matches!(ast, Ast::Int(_) | Ast::Bool(_) | Ast::Nil)
}

/// Appends IR for a fixnum, boolean or `nil` literal, or for a supported
/// primitive over such operands, and returns its value; `None` if any part cannot
/// be represented.
fn lower_scalar(ast: &Ast, builder: &mut FunctionBuilder) -> Option<ValueId> {
    match ast {
        Ast::Int(value) => Some(builder.append(
            InstructionKind::Constant(Constant::Fixnum(*value)),
            Representation::FixnumTagged,
            Effects::none(),
            None,
        )),
        Ast::Bool(value) => Some(builder.append(
            InstructionKind::Constant(Constant::Boolean(*value)),
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        )),
        Ast::Nil => Some(builder.append(
            InstructionKind::Constant(Constant::Nil),
            Representation::NilImmediate,
            Effects::none(),
            None,
        )),
        Ast::Call {
            callee: Callee::Prim(primitive) | Callee::ProvenFixnumPrim(primitive),
            args,
            span,
        } => lower_primitive(*primitive, args, *span, builder),
        _ => None,
    }
}

/// Lowers `inc`, `dec`, `not` and the binary arithmetic and comparison
/// primitives to IR unary or binary instructions with their result
/// representation and the `span` of the call. Returns `None` for other
/// primitives or arities.
fn lower_primitive(
    primitive: Prim,
    arguments: &[Ast],
    span: Option<Span>,
    builder: &mut FunctionBuilder,
) -> Option<ValueId> {
    if let Some(operation) = unary_operation(primitive) {
        let [argument] = arguments else {
            return None;
        };
        let value = lower_scalar(argument, builder)?;
        let representation = if operation == UnaryOp::Not {
            Representation::BooleanImmediate
        } else {
            Representation::FixnumTagged
        };
        return Some(builder.append(
            InstructionKind::Unary {
                op: operation,
                value,
            },
            representation,
            Effects::MAY_THROW,
            span,
        ));
    }
    let operation = binary_operation(primitive)?;
    let [left, right] = arguments else {
        return None;
    };
    let left = lower_scalar(left, builder)?;
    let right = lower_scalar(right, builder)?;
    Some(builder.append(
        InstructionKind::Binary {
            op: operation,
            left,
            right,
        },
        binary_representation(operation),
        Effects::MAY_THROW,
        span,
    ))
}

/// The IR operation of the unary primitives `inc`, `dec` and `not`; `None` for
/// any other primitive.
fn unary_operation(primitive: Prim) -> Option<UnaryOp> {
    match primitive {
        Prim::Inc => Some(UnaryOp::Inc),
        Prim::Dec => Some(UnaryOp::Dec),
        Prim::Not => Some(UnaryOp::Not),
        _ => None,
    }
}

/// The IR operation of the binary arithmetic and comparison primitives; `None`
/// for any other primitive.
fn binary_operation(primitive: Prim) -> Option<BinaryOp> {
    match primitive {
        Prim::Add => Some(BinaryOp::Add),
        Prim::Sub => Some(BinaryOp::Sub),
        Prim::Mul => Some(BinaryOp::Mul),
        Prim::Eq => Some(BinaryOp::Equal),
        Prim::Lt => Some(BinaryOp::LessThan),
        Prim::Le => Some(BinaryOp::LessThanOrEqual),
        Prim::Gt => Some(BinaryOp::GreaterThan),
        Prim::Ge => Some(BinaryOp::GreaterThanOrEqual),
        _ => None,
    }
}

/// The result representation of `operation`: a boolean immediate for the
/// comparisons, a tagged fixnum for the arithmetic.
fn binary_representation(operation: BinaryOp) -> Representation {
    if matches!(
        operation,
        BinaryOp::Equal
            | BinaryOp::LessThan
            | BinaryOp::LessThanOrEqual
            | BinaryOp::GreaterThan
            | BinaryOp::GreaterThanOrEqual
    ) {
        Representation::BooleanImmediate
    } else {
        Representation::FixnumTagged
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ir_adapter/scalar_lowering/mod.rs"]
mod tests;
