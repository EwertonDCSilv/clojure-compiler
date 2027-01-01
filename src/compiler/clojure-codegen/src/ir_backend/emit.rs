//! Emission of one IR function of the backend's subset (#505): its blocks in
//! reverse postorder, each IR block a Cranelift block with one parameter per
//! block parameter: an `f64` for an unboxed double (#1488), an `i64`
//! otherwise.
//!
//! The generic entry opens with the direct path's stack check
//! ([`FnGen::begin_checked_entry`]) and its arity dispatch reads the method
//! arguments from `argv`. [`super::subset`] has already accepted the
//! function, so a construct outside the subset here is an internal error.

mod sp_edges;

use super::branch_fusion;
use super::callbacks;
use super::calls;
use super::double;
use super::runtime;
use super::scalar::{self, exact, Operand};
use crate::constants::NIL;
use crate::diagnostics::single;
use crate::inline_double::Division;
use crate::stack_guard::StackCheck;
use crate::{CValue, FnGen};
use clojure_diagnostics::Diagnostics;
use clojure_ir::{
    BlockId, DispatchTarget, Function, FunctionAbi, FunctionId, Instruction, InstructionKind,
    MethodEntry, Module, Representation, Terminator, ValueId,
};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, Block, BlockArg, InstBuilder, MemFlagsData, TrapCode};
use cranelift_module::FuncId;
use sp_edges::SpEdges;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Emits and finalizes `function`; returns the stack check it keeps (#1167).
///
/// # Errors
///
/// An internal diagnostic when the function uses a value before its
/// definition or a construct outside the subset, which the checks of
/// [`super::subset`] exclude.
pub(super) fn function(
    generator: FnGen<'_>,
    function: &Function,
    module: &Module,
) -> Result<Option<StackCheck>, Diagnostics> {
    let mut emitter = Emitter {
        generator,
        function,
        module,
        values: HashMap::new(),
        blocks: HashMap::new(),
        arguments: None,
        uses: branch_fusion::use_counts(&function.blocks),
        boxed: clojure_ir::may_be_boxed_numbers(function),
        callbacks: callbacks::hidden_callbacks(module, function),
        sp_edges: SpEdges::default(),
    };
    let order = reverse_postorder(function);
    let parameters = emitter.generator.begin_checked_entry();
    // GC: the entry, which dominates every block, initializes the cached
    // `gc_sp` and opens the frame of the planned slots, if any. Without the
    // first, a temporary push in only one branch, such as a constant's,
    // would leave the cached `gc_sp` undefined on the other path.
    emitter
        .generator
        .enter_frame(function.root_frame_len(), false);
    emitter.bind_entry(&parameters)?;
    for &id in &order[1..] {
        let block = emitter.generator.builder.create_block();
        for parameter in &emitter.ir_block(id)?.parameters {
            let ty = match parameter.representation {
                Representation::DoubleUnboxed => types::F64,
                _ => types::I64,
            };
            emitter.generator.builder.append_block_param(block, ty);
        }
        emitter.blocks.insert(id, block);
    }
    for (index, &id) in order.iter().enumerate() {
        if index > 0 {
            emitter.enter(id)?;
        }
        emitter.body(id)?;
    }
    emitter.generator.builder.seal_all_blocks();
    Ok(emitter.generator.finalize_entry())
}

/// The state of the emission of one function.
struct Emitter<'g, 'f> {
    generator: FnGen<'g>,
    function: &'f Function,
    /// The module: its functions by `FunctionId` and its constant pool.
    module: &'f Module,
    /// The emitted value of every IR value defined so far.
    values: HashMap<ValueId, CValue>,
    /// The Cranelift block of every reachable IR block but the entry.
    blocks: HashMap<BlockId, Block>,
    /// `argc` and `argv` of a generic entry; `None` for the program entry.
    arguments: Option<(CValue, CValue)>,
    /// The number of uses of every IR value, for the branch fusion.
    uses: HashMap<ValueId, usize>,
    /// The values that may be boxed numbers, whose checked operations get
    /// the inline double path (#1181).
    boxed: BTreeSet<ValueId>,
    /// The capture-free closures that a direct call only calls, built once
    /// in the constant cache (#1470).
    callbacks: HashSet<ValueId>,
    /// The synchronized `gc_sp` each emitted edge carried (#511).
    sp_edges: SpEdges<CValue>,
}

impl<'f> Emitter<'_, 'f> {
    /// Binds the entry block parameters to the function parameters: `self`
    /// of a generic entry, whose `argc` and `argv` the arity dispatch keeps,
    /// or every parameter of a private entry.
    fn bind_entry(&mut self, parameters: &[CValue]) -> Result<(), Diagnostics> {
        let entry = self.ir_block(self.function.entry)?;
        for (parameter, value) in entry.parameters.iter().zip(parameters) {
            self.values.insert(parameter.value, *value);
        }
        if let (FunctionAbi::Tagged, [_, argc, argv]) = (self.function.abi, parameters) {
            self.arguments = Some((*argc, *argv));
        }
        Ok(())
    }

    /// Switches to the block of `id` and binds its parameters.
    fn enter(&mut self, id: BlockId) -> Result<(), Diagnostics> {
        let block = self.cl_block(id)?;
        self.generator.builder.switch_to_block(block);
        self.inherit_synchronized_sp(id);
        let values = self.generator.builder.block_params(block).to_vec();
        for (parameter, value) in self.ir_block(id)?.parameters.iter().zip(values) {
            self.values.insert(parameter.value, value);
        }
        Ok(())
    }

    /// Emits the instructions and the terminator of block `id`.
    fn body(&mut self, id: BlockId) -> Result<(), Diagnostics> {
        let block = self.ir_block(id)?;
        let fused = branch_fusion::fused_comparison(block, &self.uses);
        let count = block.instructions.len() - fused.as_ref().map_or(0, |f| f.replaced);
        for instruction in &block.instructions[..count] {
            self.instruction(instruction)?;
            if !matches!(
                instruction.kind,
                InstructionKind::SlowPathRootStore { .. }
                    | InstructionKind::SlowPathRootClear { .. }
            ) {
                // GC: a checked operation without a slow path, such as a
                // comparison of proven fixnums, has no safepoint to root for.
                self.generator.slow_path_roots.clear();
            }
        }
        self.record_edges(&block.terminator.successors());
        match fused {
            Some(fusion) => self.fused_branch(&fusion, &block.terminator),
            None => self.terminator(&block.terminator),
        }
    }

    /// Emits the `CondBranch` `terminator` fused with the comparison of
    /// `fusion`, which ends its block ([`branch_fusion`]).
    fn fused_branch(
        &mut self,
        fusion: &branch_fusion::Fusion<'_>,
        terminator: &Terminator,
    ) -> Result<(), Diagnostics> {
        let Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } = terminator
        else {
            return Err(internal("fusão fora de um CondBranch".to_owned()));
        };
        let kind = &fusion.comparison.kind;
        let operands: Vec<Operand> = kind
            .operands()
            .into_iter()
            .map(|value| self.operand(value))
            .collect::<Result<_, _>>()?;
        let (then_block, then_values) = self.edge(*then_target, then_arguments)?;
        let (else_block, else_values) = self.edge(*else_target, else_arguments)?;
        let mut then = (then_block, then_values.as_slice());
        let mut otherwise = (else_block, else_values.as_slice());
        if fusion.negated {
            std::mem::swap(&mut then, &mut otherwise);
        }
        branch_fusion::branch_on(&mut self.generator, kind, &operands, then, otherwise)
            .ok_or_else(|| internal(format!("{kind:?} não se funde ao desvio")))?;
        // GC: a fused comparison of proven fixnums has no slow path to
        // store the pending slow-path roots on.
        self.generator.slow_path_roots.clear();
        Ok(())
    }

    /// Emits `instruction` and records its result.
    fn instruction(&mut self, instruction: &Instruction) -> Result<(), Diagnostics> {
        let representation = instruction
            .representation
            .unwrap_or(Representation::UnknownTagged);
        let value = match &instruction.kind {
            InstructionKind::Constant(constant) => {
                scalar::constant(&mut self.generator, constant, representation)
            }
            InstructionKind::MakeClosure { function, .. }
                if instruction
                    .result
                    .is_some_and(|result| self.callbacks.contains(&result)) =>
            {
                self.function_value(*function)?
            }
            InstructionKind::Copy(source) => {
                let source = self.operand(*source)?;
                scalar::convert(&mut self.generator, source, representation)
            }
            InstructionKind::Unary { op, value } => {
                let operand = self.operand(*value)?;
                scalar::unary(&mut self.generator, *op, operand, exact(instruction))
            }
            InstructionKind::Binary { op, left, right } => {
                let (left, right) = (self.operand(*left)?, self.operand(*right)?);
                scalar::binary(&mut self.generator, *op, (left, right), exact(instruction))
            }
            InstructionKind::RootStore { value, slot } => {
                let value = self.tagged(*value)?;
                self.generator.set_frame_slot(*slot, value);
                return Ok(());
            }
            InstructionKind::SlowPathRootStore { value, slot } => {
                // GC: emitted in the slow path of the checked operation that
                // follows, which the verifier requires (D60 of #510).
                let value = self.tagged(*value)?;
                self.generator.slow_path_roots.push((*slot, value));
                return Ok(());
            }
            InstructionKind::RootClear { slot } => {
                // GC: the slot's value is dead at the next safepoint (#1457).
                let nil = self.generator.konst(NIL);
                self.generator.set_frame_slot(*slot, nil);
                return Ok(());
            }
            InstructionKind::SlowPathRootClear { slot } => {
                let nil = self.generator.konst(NIL);
                self.generator.slow_path_roots.push((*slot, nil));
                return Ok(());
            }
            InstructionKind::ArgvClear { word } => {
                self.clear_argv_word(*word)?;
                return Ok(());
            }
            InstructionKind::TypeTest { kind, value } => {
                let operand = self.operand(*value)?;
                scalar::type_test(&mut self.generator, *kind, operand)
            }
            InstructionKind::DoubleUnbox { op, value } => {
                let operand = self.operand(*value)?;
                double::unbox(&mut self.generator, *op, operand)
            }
            InstructionKind::DoubleBox(value) => {
                let value = self.operand(*value)?.value;
                double::box_value(&mut self.generator, value)
            }
            InstructionKind::DoubleArith { op, left, right } => {
                let operands = (self.operand(*left)?.value, self.operand(*right)?.value);
                double::arith(&mut self.generator, *op, operands)
            }
            InstructionKind::DoubleCompare { op, left, right } => {
                let operands = (self.operand(*left)?.value, self.operand(*right)?.value);
                double::compare(&mut self.generator, *op, operands)
            }
            kind @ (InstructionKind::RuntimeCall { .. }
            | InstructionKind::LoadConstant(_)
            | InstructionKind::GlobalRead(_)
            | InstructionKind::GlobalDefine { .. }) => match self.runtime(kind)? {
                Some(value) => value,
                None => return Ok(()),
            },
            other => self.call(other)?,
        };
        if let Some(result) = instruction.result {
            self.values.insert(result, value);
        }
        Ok(())
    }

    /// Emits the call or closure instruction `kind` and returns its value
    /// ([`super::calls`]).
    fn call(&mut self, kind: &InstructionKind) -> Result<CValue, Diagnostics> {
        Ok(match kind {
            InstructionKind::Call { callee, arguments } => self.direct_call(*callee, arguments)?,
            InstructionKind::CoreFast {
                op,
                callee,
                arguments,
            } => {
                let (entry, _) = self.entry(*callee)?;
                let arguments = self.tagged_all(arguments)?;
                calls::core_fast(&mut self.generator, *op, entry, &arguments)
            }
            InstructionKind::VectorOf { items } => {
                let items = self.tagged_all(items)?;
                calls::vector_of(&mut self.generator, &items)
            }
            InstructionKind::InlineCall { op, arguments } => {
                let arguments = self.tagged_all(arguments)?;
                calls::inline(&mut self.generator, *op, &arguments).ok_or_else(|| {
                    internal(format!("inline {} com aridade inválida", op.mnemonic()))
                })?
            }
            InstructionKind::CallValue { callee, arguments } => {
                let callee = self.tagged(*callee)?;
                let arguments = self.tagged_all(arguments)?;
                calls::value(&mut self.generator, callee, &arguments)
            }
            InstructionKind::Apply {
                callee,
                fixed,
                sequence,
            } => {
                let callee = self.tagged(*callee)?;
                let fixed = self.tagged_all(fixed)?;
                let sequence = self.tagged(*sequence)?;
                calls::apply(&mut self.generator, callee, &fixed, sequence)
            }
            InstructionKind::FunctionRef(function) => self.function_value(*function)?,
            InstructionKind::MakeClosure { function, captures } => {
                let (entry, arity) = self.entry(*function)?;
                let captures = self.tagged_all(captures)?;
                calls::closure(&mut self.generator, entry, arity, &captures)
            }
            InstructionKind::Capture { closure, index } => {
                let closure = self.tagged(*closure)?;
                calls::capture(&mut self.generator, closure, *index)
            }
            other => {
                return Err(internal(format!(
                    "{other:?} fora do subconjunto do backend"
                )))
            }
        })
    }

    /// Emits the runtime call, constant load, or global access `kind`
    /// ([`super::runtime`]); its value, or `None` for a global definition.
    fn runtime(&mut self, kind: &InstructionKind) -> Result<Option<CValue>, Diagnostics> {
        Ok(Some(match kind {
            InstructionKind::RuntimeCall { symbol, arguments } => {
                self.runtime_call(symbol, arguments)?
            }
            InstructionKind::LoadConstant(id) => {
                runtime::constant(&mut self.generator, &self.module.constants, *id)
                    .map_err(internal)?
            }
            InstructionKind::GlobalRead(global) => {
                runtime::global_read(&mut self.generator, global.0)
            }
            InstructionKind::GlobalDefine { global, value } => {
                let value = self.tagged(*value)?;
                runtime::global_define(&mut self.generator, global.0, value);
                return Ok(None);
            }
            other => return Err(internal(format!("{other:?} não é acesso ao runtime"))),
        }))
    }

    /// Calls the runtime function `symbol` on `arguments`, an unboxed fixnum
    /// argument as its machine word. The value of a `void` function is nil,
    /// the value the direct path gives such a primitive, as `(newline)`.
    fn runtime_call(&mut self, symbol: &str, arguments: &[ValueId]) -> Result<CValue, Diagnostics> {
        let mut words = Vec::with_capacity(arguments.len());
        let mut tagged = true;
        for &argument in arguments {
            let operand = self.operand(argument)?;
            words.push(match operand.representation {
                Representation::FixnumUnboxed => {
                    tagged = false;
                    operand.value
                }
                _ => scalar::tagged(&mut self.generator, operand),
            });
        }
        // #1172: a cons of tagged values allocates inline, `cljn_cons` being
        // its slow path; the root plan already treats the call as a safepoint.
        match (symbol, words.as_slice(), tagged) {
            ("cljn_cons", [head, tail], true) => {
                return Ok(self.generator.cons_values(*head, *tail));
            }
            // #1181: a division of tagged values, one of which may be a
            // boxed number, divides doubles inline; one with a statically
            // double operand follows IEEE 754 (#1473).
            ("cljn_div", [dividend, divisor], true) => {
                let division = if arguments.iter().any(|id| self.boxed.contains(id)) {
                    Division::MayBeDouble
                } else {
                    Division::Generic
                };
                let quotient = (*dividend, *divisor);
                return Ok(self.generator.div_values(quotient, division));
            }
            (clojure_ir::DIVIDE_DOUBLE, [dividend, divisor], true) => {
                let quotient = (*dividend, *divisor);
                return Ok(self.generator.div_values(quotient, Division::StaticDouble));
            }
            // #1471: nil is one immediate word, so `nil?` compares inline, as
            // on the direct path; an unboxed fixnum is never nil.
            ("cljn_nilp", [value], tagged) => {
                return Ok(scalar::is_nil(&mut self.generator, *value, tagged));
            }
            _ => {}
        }
        let result = runtime::call(&mut self.generator, symbol, &words).map_err(internal)?;
        Ok(result.unwrap_or_else(|| self.generator.konst(NIL)))
    }

    /// The capture-free value of function `id`, built once in the constant
    /// cache ([`FnGen::function_constant`]).
    fn function_value(&mut self, id: FunctionId) -> Result<CValue, Diagnostics> {
        let name = &self.function_at(id)?.name;
        let (_, arity) = self.entry(id)?;
        Ok(self.generator.function_constant(name, arity))
    }

    /// The function `id` of the module.
    fn function_at(&self, id: FunctionId) -> Result<&'f Function, Diagnostics> {
        self.module
            .functions
            .get(id.0 as usize)
            .ok_or_else(|| internal(format!("função f{} inexistente", id.0)))
    }

    /// The generic entry and callable arity of function `id`.
    fn entry(&self, id: FunctionId) -> Result<(FuncId, usize), Diagnostics> {
        let name = &self.function_at(id)?.name;
        self.generator
            .fn_ids
            .get(name)
            .copied()
            .ok_or_else(|| internal(format!("função {name} sem entrada declarada")))
    }

    /// Calls function `callee` directly: its generic entry with tagged
    /// `arguments` in `argv`, or its private entry with their words.
    fn direct_call(
        &mut self,
        callee: FunctionId,
        arguments: &[ValueId],
    ) -> Result<CValue, Diagnostics> {
        let target = self.function_at(callee)?;
        let (entry, _) = self.entry(callee)?;
        if let FunctionAbi::Private { .. } = target.abi {
            let words = self.private_arguments(target, arguments)?;
            return Ok(calls::private(&mut self.generator, entry, &words));
        }
        let arguments = self.tagged_all(arguments)?;
        Ok(calls::direct(&mut self.generator, entry, &arguments))
    }

    /// Leaves the frame and returns `value`: tagged from a tagged function,
    /// its own word from a private entry (ABI).
    fn return_value(&mut self, value: ValueId) -> Result<(), Diagnostics> {
        let value = match self.function.abi {
            FunctionAbi::Tagged => self.tagged(value)?,
            FunctionAbi::Private { .. } => self.operand(value)?.value,
        };
        self.leave();
        self.generator.builder.ins().return_(&[value]);
        Ok(())
    }

    /// Leaves the root frame before a return, or, in a function without one,
    /// publishes the cached `gc_sp`.
    ///
    /// GC: a call flushes `gc_sp` with its pushes and pops them only in the
    /// cached copy, so without a frame, whose exit stores its base, the global
    /// would keep the pushes of the last call. Every push is popped before a
    /// return, so the cached value is the one the function found.
    fn leave(&mut self) {
        if self.generator.frame_base.is_some() {
            self.generator.leave_frame();
        } else {
            self.generator.flush_sp();
        }
    }

    /// The words of `arguments` for the private entry `target`: an argument
    /// of an unboxed fixnum parameter as its payload, any other tagged.
    fn private_arguments(
        &mut self,
        target: &Function,
        arguments: &[ValueId],
    ) -> Result<Vec<CValue>, Diagnostics> {
        let parameters = &self.ir_function_block(target, target.entry)?.parameters;
        let mut words = Vec::with_capacity(arguments.len());
        for (argument, parameter) in arguments.iter().zip(parameters) {
            let operand = self.operand(*argument)?;
            words.push(scalar::convert(
                &mut self.generator,
                operand,
                parameter.representation,
            ));
        }
        Ok(words)
    }

    /// The block `id` of `function`.
    fn ir_function_block<'b>(
        &self,
        function: &'b Function,
        id: BlockId,
    ) -> Result<&'b clojure_ir::Block, Diagnostics> {
        function
            .block(id)
            .ok_or_else(|| internal(format!("bloco {id:?} inexistente")))
    }

    /// The tagged words of IR values `ids`, in order.
    fn tagged_all(&mut self, ids: &[ValueId]) -> Result<Vec<CValue>, Diagnostics> {
        ids.iter().map(|&id| self.tagged(id)).collect()
    }

    /// Emits `terminator`.
    fn terminator(&mut self, terminator: &Terminator) -> Result<(), Diagnostics> {
        match terminator {
            Terminator::Branch { target, arguments } => {
                let (block, arguments) = self.edge(*target, arguments)?;
                self.generator.builder.ins().jump(block, &arguments);
            }
            Terminator::CondBranch {
                condition,
                then_target,
                then_arguments,
                else_target,
                else_arguments,
            } => self.cond_branch(
                *condition,
                (*then_target, then_arguments),
                (*else_target, else_arguments),
            )?,
            Terminator::Return(value) => self.return_value(*value)?,
            Terminator::Throw(value) => {
                let value = self.tagged(*value)?;
                // INVARIANT: cljn_throw unwinds and never returns; the return
                // of its result only gives the block a terminator.
                let result = self.generator.call1(self.generator.rt.throw_, value);
                self.generator.builder.ins().return_(&[result]);
            }
            Terminator::Unreachable => {
                self.generator.builder.ins().trap(TrapCode::unwrap_user(1));
            }
            Terminator::ArityDispatch(methods) => self.dispatch(methods)?,
            Terminator::ForwardDispatch(target) => self.forward(target)?,
            other => {
                return Err(internal(format!(
                    "{other:?} fora do subconjunto do backend"
                )))
            }
        }
        Ok(())
    }

    /// Branches on the Clojure truth of `condition` to the `then` or the
    /// `else` edge, each a target and its arguments.
    fn cond_branch(
        &mut self,
        condition: ValueId,
        then: (BlockId, &[ValueId]),
        otherwise: (BlockId, &[ValueId]),
    ) -> Result<(), Diagnostics> {
        let condition = self.operand(condition)?;
        let truth = scalar::truthy(&mut self.generator, condition);
        let (then_block, then_arguments) = self.edge(then.0, then.1)?;
        let (else_block, else_arguments) = self.edge(otherwise.0, otherwise.1)?;
        self.generator.builder.ins().brif(
            truth,
            then_block,
            &then_arguments,
            else_block,
            &else_arguments,
        );
        Ok(())
    }

    /// Continues at the first method that accepts `argc`, as the direct path
    /// orders the test: exactly its fixed arity, or at least that for a
    /// variadic method; with none, throws the arity error.
    fn dispatch(&mut self, methods: &[MethodEntry]) -> Result<(), Diagnostics> {
        let (argc, argv) = self.generic_arguments()?;
        for method in methods {
            let target = self.cl_block(method.target)?;
            let (matched, next) = (self.builder_block(), self.builder_block());
            let condition = if method.arity.variadic {
                IntCC::SignedGreaterThanOrEqual
            } else {
                IntCC::Equal
            };
            let builder = &mut self.generator.builder;
            let fixed = i64::from(method.arity.fixed);
            let accepts = builder.ins().icmp_imm_s(condition, argc, fixed);
            builder.ins().brif(accepts, matched, &[], next, &[]);
            self.enter_chain_block(matched);
            let arguments = self.method_arguments(method, argc, argv);
            self.release_argv(method, (argc, argv));
            self.generator.builder.ins().jump(target, &arguments);
            self.enter_chain_block(next);
        }
        self.generator.gen_arity_error(&self.function.name, argc);
        // INVARIANT: the arity error never returns; leaving the frame keeps
        // every return balanced all the same.
        let nil = self.generator.konst(NIL);
        self.leave();
        self.generator.builder.ins().return_(&[nil]);
        Ok(())
    }

    /// After `method` has bound its arguments, stores nil in `argv` when no
    /// safepoint needs it ([`Function::releases_argv`], #1510), so the
    /// caller's roots keep no argument alive.
    fn release_argv(&mut self, method: &MethodEntry, arguments: (CValue, CValue)) {
        if !self.function.releases_argv {
            return;
        }
        let fixed = method.arity.fixed as usize;
        let variadic = method.arity.variadic;
        self.generator.release_argv(arguments, fixed, variadic);
    }

    /// Stores nil in word `word` of the generic entry's `argv`
    /// ([`InstructionKind::ArgvClear`], #1514).
    ///
    /// GC: the strict verifier proved that no argument rooted by that word is
    /// live at a later safepoint and that the word is below the fixed arity
    /// of every method reaching the clear, so the store stays inside `argv`.
    fn clear_argv_word(&mut self, word: u32) -> Result<(), Diagnostics> {
        let (_, argv) = self
            .arguments
            .ok_or_else(|| internal("argv.clear fora de uma entrada genérica".into()))?;
        self.generator.release_argv_word(argv, word);
        Ok(())
    }

    /// The arguments of `method` from `argv`: its fixed parameters, then, for
    /// a variadic method, the list of the others that `cljn_collect_rest`
    /// builds, as on the direct path.
    ///
    /// GC: the caller roots `argv`, so the fixed arguments stay valid while
    /// the rest list allocates.
    fn method_arguments(
        &mut self,
        method: &MethodEntry,
        argc: CValue,
        argv: CValue,
    ) -> Vec<BlockArg> {
        let builder = &mut self.generator.builder;
        let mut arguments: Vec<BlockArg> = (0..method.arity.fixed)
            .map(|index| {
                let offset = i32::try_from(index * 8).unwrap_or(i32::MAX);
                builder
                    .ins()
                    .load(types::I64, MemFlagsData::trusted(), argv, offset)
                    .into()
            })
            .collect();
        if method.arity.variadic {
            let fixed = i64::from(method.arity.fixed);
            let fixed = self.generator.builder.ins().iconst(types::I64, fixed);
            let collect = self.generator.rt.collect_rest;
            let rest = self.generator.call3(collect, argc, argv, fixed);
            arguments.push(rest.into());
        }
        arguments
    }

    /// Forwards the arguments of a dispatch stub to the runtime dispatcher of
    /// `target`, as the direct path's stub does: the protocol lookup on the
    /// first argument, with the missing-implementation error, or
    /// `cljn_multi_call`.
    fn forward(&mut self, target: &DispatchTarget) -> Result<(), Diagnostics> {
        let (argc, argv) = self.generic_arguments()?;
        if !self.function.root_slots.is_empty() {
            return Err(internal("stub de despacho com raízes planejadas".into()));
        }
        match target {
            DispatchTarget::Protocol { method_id, missing } => {
                self.generator.gen_dispatch(*method_id, missing, argc, argv);
            }
            DispatchTarget::Multi { method_id } => {
                let method = self.generator.builder.ins().iconst(types::I64, *method_id);
                let multi = self.generator.rt.multi_call;
                let result = self.generator.call3(multi, method, argc, argv);
                self.generator.builder.ins().return_(&[result]);
            }
        }
        Ok(())
    }

    /// `argc` and `argv` of the generic entry.
    fn generic_arguments(&self) -> Result<(CValue, CValue), Diagnostics> {
        self.arguments
            .ok_or_else(|| internal("despacho fora de uma entrada genérica".into()))
    }

    /// The block and arguments of the edge to `target`, each argument in the
    /// representation of its parameter.
    fn edge(
        &mut self,
        target: BlockId,
        arguments: &[ValueId],
    ) -> Result<(Block, Vec<BlockArg>), Diagnostics> {
        let block = self.cl_block(target)?;
        let parameters = &self.ir_block(target)?.parameters;
        let mut values = Vec::with_capacity(arguments.len());
        for (argument, parameter) in arguments.iter().zip(parameters) {
            let operand = self.operand(*argument)?;
            let value = scalar::convert(&mut self.generator, operand, parameter.representation);
            values.push(value.into());
        }
        Ok((block, values))
    }

    /// A new Cranelift block for the dispatch chain.
    fn builder_block(&mut self) -> Block {
        self.generator.builder.create_block()
    }

    /// The tagged word of IR value `id`.
    fn tagged(&mut self, id: ValueId) -> Result<CValue, Diagnostics> {
        let operand = self.operand(id)?;
        Ok(scalar::tagged(&mut self.generator, operand))
    }

    /// The emitted value of `id` with its IR representation.
    fn operand(&self, id: ValueId) -> Result<Operand, Diagnostics> {
        let value = *self
            .values
            .get(&id)
            .ok_or_else(|| internal(format!("{id:?} usado antes da definição")))?;
        let representation = *self
            .function
            .representations
            .get(&id)
            .ok_or_else(|| internal(format!("{id:?} sem representação")))?;
        Ok(Operand {
            value,
            representation,
            may_be_boxed: self.boxed.contains(&id),
        })
    }

    /// The IR block `id`.
    fn ir_block(&self, id: BlockId) -> Result<&'f clojure_ir::Block, Diagnostics> {
        self.function
            .block(id)
            .ok_or_else(|| internal(format!("bloco {id:?} inexistente")))
    }

    /// The Cranelift block of the reachable non-entry IR block `id`.
    fn cl_block(&self, id: BlockId) -> Result<Block, Diagnostics> {
        self.blocks
            .get(&id)
            .copied()
            .ok_or_else(|| internal(format!("bloco {id:?} sem bloco Cranelift")))
    }
}

/// The blocks reachable from the entry in reverse postorder, the entry
/// first, so each block follows every block that dominates it.
fn reverse_postorder(function: &Function) -> Vec<BlockId> {
    let mut visited = HashSet::from([function.entry]);
    let mut postorder = Vec::new();
    let mut stack = vec![(function.entry, 0usize)];
    while let Some((id, next)) = stack.pop() {
        let successors = function
            .block(id)
            .map(|block| block.terminator.successors())
            .unwrap_or_default();
        match successors.get(next) {
            Some(&successor) => {
                stack.push((id, next + 1));
                if visited.insert(successor) {
                    stack.push((successor, 0));
                }
            }
            None => postorder.push(id),
        }
    }
    postorder.reverse();
    postorder
}

/// An internal error of the backend, which the subset checks exclude.
fn internal(message: String) -> Diagnostics {
    single(format!("erro interno do backend IR: {message}"))
}
