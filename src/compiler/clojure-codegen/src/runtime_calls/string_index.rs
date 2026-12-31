//! Inline indexing of ASCII strings for `nth` and `.charAt` (#1386).
//!
//! Since #1099 and #1361 a `T_STR` caches in its header word whether its text is
//! all ASCII. For such text UTF-16 unit `i` is byte `i`, so an index read of an
//! in-range fixnum loads one byte and tags it as a Char. Every other case takes
//! the general call, which owns the JVM's semantics and exceptions: another
//! type, text without the ASCII mark (including text whose cache is not yet
//! computed, which that call computes), and an index out of range or not a
//! fixnum.

use crate::constants::{OBJ_HASH, STR_DATA, STR_LEN, STR_UNITS_ASCII, T_STR};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, Block, InstBuilder};
use cranelift_module::FuncId;

/// The linkage name of the compiled-core `.charAt`, `__cljn-host-charAt-1`.
const CHAR_AT: &str = "clojure_core____cljn-host-charAt-1";

impl FnGen<'_> {
    /// Whether `coll` is a non-null, 8-byte-aligned heap pointer, whose
    /// header may be read, and `idx` a tagged fixnum.
    pub(crate) fn heap_and_fixnum_guard(&mut self, coll: CValue, idx: CValue) -> CValue {
        let ins = self.builder.ins();
        let low3 = ins.band_imm_s(coll, 7);
        let aligned = self.builder.ins().icmp_imm_s(IntCC::Equal, low3, 0);
        let nonzero = self.builder.ins().icmp_imm_s(IntCC::NotEqual, coll, 0);
        let pointer = self.builder.ins().band(aligned, nonzero);
        let tag = self.builder.ins().band_imm_s(idx, 1);
        let fixnum = self.builder.ins().icmp_imm_s(IntCC::NotEqual, tag, 0);
        self.builder.ins().band(pointer, fixnum)
    }

    /// Emits from `block` the ASCII string read of `coll` at the tagged fixnum
    /// `idx`, where `coll` passed [`Self::heap_and_fixnum_guard`]: jumps to
    /// `merge` with the Char of byte `idx` of an ASCII `T_STR` when `idx` is
    /// within its length, and to `slow` otherwise. Calls nothing.
    ///
    /// INVARIANT: the type byte and the hash word are header fields of every
    /// heap object; `Str.len` and `Str.data` are read only once the type is
    /// `T_STR`. A negative index is out of range in unsigned order.
    pub(crate) fn string_index_block(
        &mut self,
        block: Block,
        (coll, idx): (CValue, CValue),
        slow: Block,
        merge: Block,
    ) {
        let ascii_b = self.builder.create_block();
        let read_b = self.builder.create_block();
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
        let ty = self.builder.ins().load(types::I8, M::trusted(), coll, 0);
        let word = self.builder.ins().uload32(M::trusted(), coll, OBJ_HASH);
        let is_str = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_STR);
        let mark = self.builder.ins().band_imm_s(word, STR_UNITS_ASCII);
        let ascii = self.builder.ins().icmp_imm_s(IntCC::NotEqual, mark, 0);
        let ascii_str = self.builder.ins().band(is_str, ascii);
        self.builder.ins().brif(ascii_str, ascii_b, &[], slow, &[]);

        self.builder.switch_to_block(ascii_b);
        self.builder.seal_block(ascii_b);
        let index = self.builder.ins().sshr_imm_s(idx, 1);
        let len = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, STR_LEN);
        let outside = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, index, len);
        self.builder.ins().brif(outside, slow, &[], read_b, &[]);

        self.builder.switch_to_block(read_b);
        self.builder.seal_block(read_b);
        let data = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, STR_DATA);
        let address = self.builder.ins().iadd(data, index);
        let byte = self
            .builder
            .ins()
            .uload8(types::I64, M::trusted(), address, 0);
        let shifted = self.builder.ins().ishl_imm_s(byte, 3);
        let char = self.builder.ins().bor_imm_s(shifted, 4);
        self.builder.ins().jump(merge, &[char.into()]);
    }

    /// Lowers `(.charAt s i)`, a direct call to the compiled-core
    /// `__cljn-host-charAt-1`, with the inline ASCII read and the call as its
    /// slow path; `Ok(None)`, emitting nothing, for any other call. Net-zero
    /// shadow-stack effect.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(super) fn gen_char_at(
        &mut self,
        name: &str,
        args: &[Ast],
    ) -> Result<Option<CValue>, Diagnostic> {
        let [string, index] = args else {
            return Ok(None);
        };
        if name != CHAR_AT {
            return Ok(None);
        }
        self.stats.borrow_mut().inline_core_calls += 1;
        let (coll, coll_pushed) = self.operand(string)?;
        let (idx, idx_pushed) = self.operand(index)?;
        // INVARIANT: the caller lowers calls to declared top-level functions,
        // each with an entry in `fn_ids`.
        let (callee, _) = self.fn_ids[name];
        let char = self.char_at_values(coll, idx, callee);
        self.gc_popn(usize::from(coll_pushed) + usize::from(idx_pushed));
        Ok(Some(char))
    }

    /// The Char at fixnum `idx` of the ASCII string `coll`, read inline, or
    /// the result of the generic call of `callee`, the compiled-core
    /// `.charAt`, for any other operands. Shared by the direct path and the
    /// IR backend (#1455).
    ///
    /// GC: the caller keeps `coll` and `idx` rooted; the slow path stores the
    /// pending slow-path roots of the IR backend first.
    pub(crate) fn char_at_values(&mut self, coll: CValue, idx: CValue, callee: FuncId) -> CValue {
        let string_b = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let guard = self.heap_and_fixnum_guard(coll, idx);
        self.builder.ins().brif(guard, string_b, &[], slow, &[]);
        self.string_index_block(string_b, (coll, idx), slow, merge);

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let general = self.core_slow_call_to(callee, &[coll, idx]);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_calls/string_index/mod.rs"]
mod tests;
