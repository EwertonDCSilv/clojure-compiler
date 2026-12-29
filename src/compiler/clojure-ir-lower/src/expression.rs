//! Lowering of values and control flow into SSA blocks: literals, locals,
//! `do`, `let`, `if`, `loop`, `recur` and `throw`; [`calls`] lowers calls,
//! function values, closures, and captures.
//!
//! Analyzer locals are mutable slots; the lowering maps each slot to the SSA
//! value bound to it in the current scope. `if` joins through a block
//! parameter, and a loop or method header takes one parameter per binding, so
//! `recur` evaluates every argument before the single branch that rebinds them.
//! No optimization happens here: every merged value is `UnknownTagged`.

use crate::constants::{immediate, pool_item};
use crate::coverage::unsupported;
use crate::error::{LowerError, LowerErrorKind};
use crate::linkage::Linkage;
use clojure_analyzer::{Ast, Callee, Prim};
use clojure_ir::{
    BlockId, Effects, FunctionBuilder, InstructionKind, Module, PoolItem, Representation,
    Terminator, ValueId,
};
use clojure_span::Span;
use std::collections::BTreeMap;

mod calls;

/// The result of lowering an expression: its value in the current block, or
/// `None` when control left the block (`recur`, `throw`), which ends it.
pub(crate) type Flow = Option<ValueId>;

/// Effects of `LoadConstant`: the first evaluation builds the constant.
const CONSTANT_CACHE: Effects = Effects::READS_STATE
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT);

/// A block that `recur` can branch to, with the slots it rebinds.
struct RecurTarget {
    block: BlockId,
    slots: Vec<u32>,
}

/// Lowers the expressions of one IR function.
pub(crate) struct Lowerer<'m> {
    /// The function being built.
    pub(crate) builder: FunctionBuilder,
    module: &'m mut Module,
    linkage: &'m mut Linkage,
    name: String,
    span: Option<Span>,
    locals: BTreeMap<u32, ValueId>,
    targets: Vec<RecurTarget>,
    /// The running closure (`self`) whose captures the body reads; `None`
    /// outside a lambda.
    closure: Option<ValueId>,
    /// One past the highest capture index the body reads.
    captures_read: u32,
}

impl<'m> Lowerer<'m> {
    /// A lowerer of function `name`, interning constants into `module` and
    /// resolving functions through `linkage`.
    pub(crate) fn new(
        name: &str,
        span: Option<Span>,
        module: &'m mut Module,
        linkage: &'m mut Linkage,
    ) -> Self {
        let mut builder = FunctionBuilder::new(name);
        builder.set_span(span);
        Self {
            builder,
            module,
            linkage,
            name: name.to_owned(),
            span,
            locals: BTreeMap::new(),
            targets: Vec::new(),
            closure: None,
            captures_read: 0,
        }
    }

    /// Makes `this`, the `self` entry parameter, the closure whose captures
    /// the body reads.
    pub(crate) fn enter_closure(&mut self, this: ValueId) {
        self.closure = Some(this);
    }

    /// One past the highest capture index the body read.
    pub(crate) fn captures_read(&self) -> u32 {
        self.captures_read
    }

    /// An error of `kind` in this function.
    pub(crate) fn error(&self, kind: LowerErrorKind) -> LowerError {
        LowerError {
            function: self.name.clone(),
            kind,
            span: self.span,
        }
    }

    /// Lowers `body` in `header`, whose parameters bind `slots` and which
    /// `recur` re-enters, then returns the body value when control reaches
    /// the end. Bindings made here do not outlive the call.
    pub(crate) fn recur_body(
        &mut self,
        header: BlockId,
        slots: Vec<u32>,
        body: &Ast,
    ) -> Result<Flow, LowerError> {
        let saved = self.locals.clone();
        for (slot, value) in slots.iter().zip(self.builder.parameters(header)) {
            self.locals.insert(*slot, value);
        }
        self.targets.push(RecurTarget {
            block: header,
            slots,
        });
        let flow = self.expression(body);
        self.targets.pop();
        self.locals = saved;
        flow
    }

    /// Lowers `ast` into the current block.
    pub(crate) fn expression(&mut self, ast: &Ast) -> Result<Flow, LowerError> {
        if let Some((construct, owner)) = unsupported(ast) {
            return Err(self.error(LowerErrorKind::Unsupported { construct, owner }));
        }
        match ast {
            Ast::Local(slot) => self.local(*slot).map(Some),
            Ast::Do(items) => self.sequence(items),
            Ast::Let { slots, body } => self.bind(slots, body),
            Ast::Loop { slots, body } => self.repeat(slots, body),
            Ast::Recur(arguments) => self.recur(arguments),
            Ast::If(test, then, otherwise) => self.branch(test, [then, otherwise]),
            Ast::Call {
                callee: Callee::Prim(Prim::Throw),
                args,
                span,
            } => self.throw(args, *span),
            Ast::Call {
                callee: Callee::Fn(name),
                args,
                span,
            } => self.direct_call(name, args, *span),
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
            _ => Ok(Some(self.literal(ast)?)),
        }
    }

    /// The value bound to `slot`.
    fn local(&self, slot: u32) -> Result<ValueId, LowerError> {
        self.locals
            .get(&slot)
            .copied()
            .ok_or_else(|| self.error(LowerErrorKind::UnboundLocal(slot)))
    }

    /// Lowers a literal: an immediate constant or a pool entry.
    fn literal(&mut self, ast: &Ast) -> Result<ValueId, LowerError> {
        if let Some(constant) = immediate(ast) {
            let representation = constant.representation();
            let kind = InstructionKind::Constant(constant);
            return Ok(self
                .builder
                .append(kind, representation, Effects::none(), None));
        }
        let Some(PoolItem::Pooled(id)) = pool_item(ast, self.module) else {
            // INVARIANT: `unsupported` admits only constant literals here.
            return Err(self.error(LowerErrorKind::Invalid(format!(
                "literal sem constante: {ast:?}"
            ))));
        };
        Ok(self.builder.append(
            InstructionKind::LoadConstant(id),
            Representation::HeapReference,
            CONSTANT_CACHE,
            None,
        ))
    }

    /// Lowers `items` in order and keeps the last value; `(do)` is nil.
    fn sequence(&mut self, items: &[Ast]) -> Result<Flow, LowerError> {
        let mut last = None;
        for item in items {
            let Some(value) = self.expression(item)? else {
                return Ok(None);
            };
            last = Some(value);
        }
        match last {
            Some(value) => Ok(Some(value)),
            None => Ok(Some(self.literal(&Ast::Nil)?)),
        }
    }

    /// Lowers the initializers of `slots` in order, each seeing the previous
    /// bindings, and returns their values; `None` when one leaves the block.
    fn initialize(&mut self, slots: &[(u32, Ast)]) -> Result<Option<Vec<ValueId>>, LowerError> {
        let mut values = Vec::with_capacity(slots.len());
        for (slot, initializer) in slots {
            let Some(value) = self.expression(initializer)? else {
                return Ok(None);
            };
            self.locals.insert(*slot, value);
            values.push(value);
        }
        Ok(Some(values))
    }

    /// Lowers `let`: sequential bindings, then the body.
    fn bind(&mut self, slots: &[(u32, Ast)], body: &Ast) -> Result<Flow, LowerError> {
        let saved = self.locals.clone();
        let flow = match self.initialize(slots)? {
            Some(_) => self.expression(body),
            None => Ok(None),
        };
        self.locals = saved;
        flow
    }

    /// Lowers `loop`: the initial values enter a header with one parameter
    /// per binding, which `recur` re-enters.
    fn repeat(&mut self, slots: &[(u32, Ast)], body: &Ast) -> Result<Flow, LowerError> {
        let saved = self.locals.clone();
        let Some(initial) = self.initialize(slots)? else {
            self.locals = saved;
            return Ok(None);
        };
        self.locals = saved;
        let header = self
            .builder
            .create_block(&vec![Representation::UnknownTagged; slots.len()]);
        self.builder.terminate(Terminator::Branch {
            target: header,
            arguments: initial,
        });
        self.builder.switch_to_block(header);
        let bound = slots.iter().map(|(slot, _)| *slot).collect();
        self.recur_body(header, bound, body)
    }

    /// Lowers `recur`: every argument first, then one branch to the target.
    fn recur(&mut self, arguments: &[Ast]) -> Result<Flow, LowerError> {
        let Some(target) = self.targets.last() else {
            return Err(self.error(LowerErrorKind::RecurWithoutTarget));
        };
        let (block, expected) = (target.block, target.slots.len());
        if arguments.len() != expected {
            return Err(self.error(LowerErrorKind::RecurArity {
                expected,
                actual: arguments.len(),
            }));
        }
        let mut values = Vec::with_capacity(arguments.len());
        for argument in arguments {
            let Some(value) = self.expression(argument)? else {
                return Ok(None);
            };
            values.push(value);
        }
        self.builder.terminate(Terminator::Branch {
            target: block,
            arguments: values,
        });
        Ok(None)
    }

    /// Lowers `if`: both sides branch to a join created by the first side
    /// that reaches its end; no join exists when neither does.
    fn branch(&mut self, test: &Ast, sides: [&Ast; 2]) -> Result<Flow, LowerError> {
        let Some(condition) = self.expression(test)? else {
            return Ok(None);
        };
        let blocks = [
            self.builder.create_block(&[]),
            self.builder.create_block(&[]),
        ];
        self.builder.terminate(Terminator::CondBranch {
            condition,
            then_target: blocks[0],
            then_arguments: Vec::new(),
            else_target: blocks[1],
            else_arguments: Vec::new(),
        });
        let mut join = None;
        for (block, side) in blocks.into_iter().zip(sides) {
            self.builder.switch_to_block(block);
            let saved = self.locals.clone();
            let flow = self.expression(side)?;
            self.locals = saved;
            if let Some(value) = flow {
                let target = *join.get_or_insert_with(|| {
                    self.builder.create_block(&[Representation::UnknownTagged])
                });
                self.builder.terminate(Terminator::Branch {
                    target,
                    arguments: vec![value],
                });
            }
        }
        let Some(join) = join else {
            return Ok(None);
        };
        self.builder.switch_to_block(join);
        Ok(self.builder.parameters(join).first().copied())
    }

    /// Lowers `throw`: its one argument ends the block.
    fn throw(&mut self, arguments: &[Ast], span: Option<Span>) -> Result<Flow, LowerError> {
        let [value] = arguments else {
            let mut error = self.error(LowerErrorKind::ThrowArity(arguments.len()));
            error.span = span.or(error.span);
            return Err(error);
        };
        let Some(value) = self.expression(value)? else {
            return Ok(None);
        };
        self.builder.terminate(Terminator::Throw(value));
        Ok(None)
    }
}
