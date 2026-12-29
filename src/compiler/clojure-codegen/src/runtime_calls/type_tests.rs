//! Inline type tests (#484).
//!
//! `__cljn-persistent-vector?`, `__cljn-host-object?` and `map?` lower to a check
//! of the operand's tag and object type byte instead of a runtime call, because
//! `reduce` dispatches on them on every call. A value has one of the tested
//! types when it is an aligned, non-null heap pointer whose header starts with
//! one of the type bytes of [`type_test_tags`]; every immediate answers `false`,
//! as `obj_type` returns 0 for it. `int?` as the test of an `if` checks the
//! fixnum tag bit in line and calls the runtime only for other values (#1370).
//!
//! As a value the test yields `true` or `false`. As the test of an `if`,
//! [`FnGen::type_test_condition`] branches on the type byte directly, without
//! materializing the boolean.
//!
//! ABI: the type byte at offset 0 of an object (`Obj.type`) and the tags match
//! runtime/00_types.c, and the pointer guard is the one of the inline `nth`.
//! GC: the test reads the header and does not allocate; the operand stays rooted
//! by [`FnGen::operand`] until the condition is computed.

use crate::constants::{type_test_tags, FALSEV, PV_COUNT, TRUEV, VECTOR_LAYOUT_TYPES};
use crate::runtime_abi::{gc_effect, GcEffect};
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Callee, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder, MemFlagsData as M};

impl FnGen<'_> {
    /// ABI: both vector types share count and indexed storage in runtime/00_types.c.
    pub(crate) fn vector_layout_guard(&mut self, ty: CValue) -> CValue {
        self.type_byte_in(ty, &VECTOR_LAYOUT_TYPES)
    }

    /// Reads the tagged count directly for either vector layout. The runtime
    /// handles all other types, including lazy realization or error paths.
    /// GC: roots the operand until the allocating fallback has returned.
    /// # Errors
    /// Propagates argument lowering failures.
    pub(crate) fn gen_count_fast(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let (value, pushed) = self.operand(&args[0])?;
        let count = self.count_values(value);
        self.gc_popn(pushed as usize);
        Ok(count)
    }

    /// The count of the evaluated `value`: the count field of either vector
    /// layout, else `cljn_count`. Shared by the direct path and the IR
    /// backend (#1456).
    ///
    /// GC: the caller keeps `value` rooted; the slow path stores the pending
    /// slow-path roots of the IR backend first.
    pub(crate) fn count_values(&mut self, value: CValue) -> CValue {
        let header = self.builder.create_block();
        let vector = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let pointer = self.is_heap_pointer(value);
        self.builder.ins().brif(pointer, header, &[], slow, &[]);
        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self.builder.ins().load(types::I8, M::trusted(), value, 0);
        let is_vector = self.vector_layout_guard(ty);
        self.builder.ins().brif(is_vector, vector, &[], slow, &[]);

        self.builder.switch_to_block(vector);
        self.builder.seal_block(vector);
        let count = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), value, PV_COUNT);
        let tagged = self.fix_retag(count);
        self.builder.ins().jump(merge, &[tagged.into()]);

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let result = self.call1(self.rt.count, value);
        self.builder.ins().jump(merge, &[result.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Lowers a call of the inline type-test primitive `prim` to `true` or
    /// `false` without a runtime call.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_type_test(&mut self, prim: Prim, args: &[Ast]) -> Result<CValue, Diagnostic> {
        // INVARIANT: the dispatcher routes only primitives of `type_test_tags` here.
        let tags = type_test_tags(prim).expect("inline type-test primitive");
        let matches = self.type_test_operand(&args[0], tags)?;
        let truev = self.konst(TRUEV);
        let falsev = self.konst(FALSEV);
        Ok(self.builder.ins().select(matches, truev, falsev))
    }

    /// The branch condition of an `if` whose `test` is an inline type test, or
    /// `None` for any other test, which the caller evaluates as a value.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn type_test_condition(&mut self, test: &Ast) -> Result<Option<CValue>, Diagnostic> {
        let Ast::Call {
            callee: Callee::Prim(prim),
            args,
            ..
        } = test
        else {
            return Ok(None);
        };
        if *prim == Prim::IntP {
            return self.int_test_operand(&args[0]).map(Some);
        }
        let Some(tags) = type_test_tags(*prim) else {
            return Ok(None);
        };
        self.type_test_operand(&args[0], tags).map(Some)
    }

    /// Evaluates `arg` and returns an `i8` that is nonzero when it is an
    /// integer of `int?` (#1370): a fixnum answers in line, by its tag bit;
    /// any other value, a boxed Long or a Byte, asks `cljn_intp`.
    /// GC: `cljn_intp` does not allocate (its `noalloc` in abi.tsv, #1263);
    /// the operand stays rooted until the merge.
    fn int_test_operand(&mut self, arg: &Ast) -> Result<CValue, Diagnostic> {
        debug_assert_eq!(gc_effect("cljn_intp"), Some(GcEffect::NoAlloc));
        let (value, pushed) = self.operand(arg)?;
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I8);
        let tag = self.builder.ins().band_imm_s(value, 1);
        let fixnum = self.builder.ins().icmp_imm_s(IntCC::NotEqual, tag, 0);
        self.builder
            .ins()
            .brif(fixnum, merge, &[fixnum.into()], slow, &[]);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        let answer = self.call1(self.rt.intp, value);
        let integer = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::NotEqual, answer, FALSEV);
        self.builder.ins().jump(merge, &[integer.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.gc_popn(pushed as usize);
        Ok(self.builder.block_params(merge)[0])
    }

    /// Evaluates `arg` and returns an `i8` that is nonzero when it is a heap
    /// object whose type byte is one of `tags`.
    fn type_test_operand(&mut self, arg: &Ast, tags: &[i64]) -> Result<CValue, Diagnostic> {
        let (value, pushed) = self.operand(arg)?;
        let matches = self.type_test_value(value, tags);
        self.gc_popn(pushed as usize);
        Ok(matches)
    }

    /// An `i8` that is nonzero when the tagged `value` is a heap object whose
    /// type byte is one of `tags` (non-empty). The IR backend emits its
    /// `TypeTest` through it too (#1441).
    pub(crate) fn type_test_value(&mut self, value: CValue, tags: &[i64]) -> CValue {
        let header = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I8);
        let no = self.builder.ins().iconst(types::I8, 0);
        // Reading the type byte is safe only for an aligned non-null pointer.
        let low3 = self.builder.ins().band_imm_s(value, 7);
        let aligned = self.builder.ins().icmp_imm_s(IntCC::Equal, low3, 0);
        let nonzero = self.builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0);
        let pointer = self.builder.ins().band(aligned, nonzero);
        self.builder
            .ins()
            .brif(pointer, header, &[], merge, &[no.into()]);
        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self.builder.ins().load(types::I8, M::trusted(), value, 0);
        let matches = self.type_byte_in(ty, tags);
        self.builder.ins().jump(merge, &[matches.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Whether the loaded type byte `ty` equals one of `tags` (non-empty).
    fn type_byte_in(&mut self, ty: CValue, tags: &[i64]) -> CValue {
        let mut matches = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, tags[0]);
        for &tag in &tags[1..] {
            let this = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, tag);
            matches = self.builder.ins().bor(matches, this);
        }
        matches
    }
}
