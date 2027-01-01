//! Direct runtime calls for HTTP, transient, string-split, tagged EDN reads,
//! runtime-query, mutable-reference, string-builder, host-object, regex and
//! print-hook primitives, binary `=` and `max`/`min` (inline fixnum paths in
//! [`equality`] and [`extremum`]) and inline type tests ([`type_tests`]).
//! It also holds the inline fixnum paths of direct calls to compiled-core
//! functions ([`core_fast_calls`]) and of the promoting arithmetic
//! ([`promoting_arith`]), the flag branches of `if` tests
//! ([`branch_conditions`]), and the inline read of `(:k m)` on a record or an
//! array map ([`keyword_reads`]).
//!
//! These primitives lower to one call into the runtime with net-zero root-stack
//! effect (`una`/`bin`/`tern`), so their dispatch lives here instead of the main
//! primitive `match` in `lib.rs` (tidy for #290). Arities were validated by the
//! analyzer. ABI: see the matching fields of [`crate::runtime_abi::Runtime`].

mod branch_conditions;
mod core_fast_calls;
mod division;
mod equality;
mod extremum;
mod keyword_reads;
mod promoting_arith;
mod seq_steps;
mod string_index;
mod type_tests;
mod vector_nth;

pub(crate) use branch_conditions::{constant_test, Targets};

use crate::diagnostics::single_d;
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, BuilderOp, HostObjectOp, Prim, PrintOp, QueryOp, RefOp, RegexOp};
use clojure_diagnostics::Diagnostic;

impl FnGen<'_> {
    /// Lowers `get`, selecting the literal-keyword runtime entries, and for
    /// two arguments the inline read of a record field or an array-map entry
    /// (#1168). All other
    /// receiver types retain the generic runtime contract.
    /// # Errors
    /// Propagates operand lowering failures.
    pub(crate) fn gen_get(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        match (args.len(), &args[1]) {
            (3, Ast::Keyword(_)) => self.tern(self.rt.p_get_keyword_or, args),
            (3, _) => self.tern(self.rt.p_get_or, args),
            (_, Ast::Keyword(_)) => {
                let (coll, coll_pushed) = self.operand(&args[0])?;
                let (key, key_pushed) = self.operand(&args[1])?;
                let value = self.keyword_get_values(coll, key);
                self.gc_popn(coll_pushed as usize + key_pushed as usize);
                Ok(value)
            }
            _ => self.bin(self.rt.p_get, args),
        }
    }

    /// Lowers a primitive that is a single direct runtime call.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures; a primitive not handled here is an
    /// internal compiler error (E0120).
    pub(crate) fn gen_runtime_call(
        &mut self,
        prim: Prim,
        args: &[Ast],
    ) -> Result<CValue, Diagnostic> {
        match prim {
            Prim::Max | Prim::Min => self.gen_extremum(prim, args),
            Prim::Query(QueryOp::FnP) => self.una(self.rt.fnp, args),
            Prim::Query(QueryOp::SortedP) => self.una(self.rt.sortedp, args),
            Prim::Query(QueryOp::SetP) => self.una(self.rt.setp, args),
            Prim::Query(QueryOp::Satisfies) => self.bin(self.rt.satisfies, args),
            Prim::Query(QueryOp::GensymNext) => Ok(self.call0(self.rt.gensym_next)),
            Prim::Query(QueryOp::RandomUuid) => Ok(self.call0(self.rt.random_uuid)),
            Prim::Query(QueryOp::TypeKey) => self.una(self.rt.type_key, args),
            Prim::Query(QueryOp::UuidParse) => self.una(self.rt.uuid_parse, args),
            Prim::Query(QueryOp::ClassCode) => self.una(self.rt.class_code, args),
            Prim::Query(QueryOp::ZeroP) => self.gen_zero_predicate(args),
            Prim::Query(QueryOp::Seq) => self.una(self.rt.seq, args),
            Prim::Query(QueryOp::LazySeq) => self.una(self.rt.lazy_seq, args),
            Prim::Query(QueryOp::LazyFilter) => self.bin(self.rt.lazy_filter, args),
            Prim::Query(QueryOp::LazyRange) => self.tern(self.rt.lazy_range, args),
            Prim::Query(QueryOp::ClassIsa) => self.bin(self.rt.class_isa, args),
            Prim::Query(QueryOp::MapEntry) => self.bin(self.rt.map_entry, args),
            Prim::Query(QueryOp::Identical) => self.bin(self.rt.identical, args),
            Prim::Query(QueryOp::SetReaderClass) => self.bin(self.rt.reader_class, args),
            Prim::Query(QueryOp::Capability) => self.bin(self.rt.capability, args),
            Prim::Query(QueryOp::BitAnd) => self.bin(self.rt.bit_and, args),
            Prim::Query(QueryOp::Bits) => self.tern(self.rt.bits, args),
            Prim::Query(QueryOp::LongOf) => self.una(self.rt.long_of, args),
            Prim::Query(QueryOp::UncheckedLong) => self.una(self.rt.unchecked_long, args),
            Prim::Query(QueryOp::UncheckedInt) => self.una(self.rt.unchecked_int, args),
            Prim::Query(QueryOp::LongFromHalves) => self.bin(self.rt.long_from_halves, args),
            Prim::Query(QueryOp::BigIntParse) => self.tern(self.rt.bigint_parse, args),
            Prim::Query(QueryOp::IntegerToString) => self.bin(self.rt.integer_to_string, args),
            Prim::Query(QueryOp::PromotingArith) => self.gen_promoting_arith(args),
            Prim::Query(QueryOp::Math) => self.tern(self.rt.math, args),
            Prim::Query(QueryOp::HashEq) => self.tern(self.rt.hasheq, args),
            Prim::Query(QueryOp::ProcessControl) => self.tern(self.rt.process_control, args),
            Prim::Query(QueryOp::MultiMethod) => self.bin(self.rt.multi_method, args),
            Prim::Query(QueryOp::MultiDispatchFn) => self.una(self.rt.multi_dispatch_fn, args),
            Prim::Query(QueryOp::MultiRecord) => self.bin(self.rt.multi_record, args),
            Prim::Query(QueryOp::MultiId) => self.una(self.rt.multi_id, args),
            Prim::Query(QueryOp::DoubleToInteger) => self.bin(self.rt.double_to_integer, args),
            Prim::Query(QueryOp::RatioPart) => self.bin(self.rt.ratio_part, args),
            Prim::Query(QueryOp::SortedEmptyBy) => self.bin(self.rt.sorted_empty_by, args),
            Prim::Query(QueryOp::SortedComparator) => self.una(self.rt.sorted_comparator, args),
            Prim::Query(QueryOp::ToBigDec) => self.una(self.rt.to_bigdec, args),
            Prim::Query(QueryOp::BigDecInteger) => self.una(self.rt.bigdec_integer, args),
            Prim::Query(QueryOp::SetNotFnHook) => self.una(self.rt.set_not_fn_hook, args),
            Prim::Query(QueryOp::SetNoMethodHook) => self.una(self.rt.set_no_method_hook, args),
            Prim::Query(QueryOp::SetCastHook) => self.una(self.rt.set_cast_hook, args),
            Prim::Query(QueryOp::SetArityHook) => self.una(self.rt.set_arity_hook, args),
            Prim::Query(QueryOp::SetMultiIsaHook) => self.una(self.rt.set_multi_isa_hook, args),
            Prim::Query(QueryOp::SetStackOverflowHook) => {
                self.una(self.rt.set_stack_overflow_hook, args)
            }
            Prim::Query(QueryOp::VecMeta) => self.una(self.rt.vec_meta, args),
            Prim::Query(QueryOp::VecWithMeta) => self.bin(self.rt.vec_with_meta, args),
            Prim::Query(QueryOp::Subvec) => self.tern(self.rt.subvec, args),
            Prim::Query(QueryOp::PersistentVectorP) | Prim::HostObject(HostObjectOp::IsHost) => {
                self.gen_type_test(prim, args)
            }
            Prim::Ref(RefOp::New) => self.bin(self.rt.ref_new, args),
            Prim::Ref(RefOp::Get) => self.una(self.rt.ref_get, args),
            Prim::Ref(RefOp::Put) => self.tern(self.rt.ref_put, args),
            Prim::Ref(RefOp::Kind) => self.una(self.rt.ref_kind, args),
            Prim::Ref(RefOp::Meta) => self.una(self.rt.ref_meta, args),
            Prim::Ref(RefOp::SetMeta) => self.bin(self.rt.ref_set_meta, args),
            Prim::Ref(RefOp::Watches) => self.una(self.rt.ref_watches, args),
            Prim::Ref(RefOp::SetWatches) => self.bin(self.rt.ref_set_watches, args),
            Prim::Builder(op) => self.gen_builder_call(op, args),
            Prim::HostObject(HostObjectOp::New) => self.bin(self.rt.host_object_new, args),
            Prim::HostObject(HostObjectOp::Class) => self.una(self.rt.host_object_class, args),
            Prim::HostObject(HostObjectOp::Slot) => self.bin(self.rt.host_object_slot, args),
            Prim::HostObject(HostObjectOp::Set) => self.tern(self.rt.host_object_set, args),
            Prim::Regex(RegexOp::Compile) => self.una(self.rt.regex_compile, args),
            Prim::Regex(RegexOp::Find) => self.tern(self.rt.regex_find, args),
            Prim::Regex(RegexOp::Matches) => self.bin(self.rt.regex_matches, args),
            Prim::Regex(RegexOp::Slice) => self.tern(self.rt.regex_slice, args),
            Prim::Regex(RegexOp::Next) => self.bin(self.rt.regex_next, args),
            Prim::PrintMethod(PrintOp::SetHook) => self.una(self.rt.print_set_hook, args),
            Prim::PrintMethod(PrintOp::Native) => self.bin(self.rt.print_native, args),
            Prim::StrSplit => self.bin(self.rt.str_split, args),
            Prim::ReadStringTagged => self.bin(self.rt.read_string_tagged, args),
            Prim::ProcessRun => self.bin(self.rt.process_run, args),
            Prim::ReadFromTagged => self.bin(self.rt.read_from_tagged, args),
            Prim::Jvm => self.tern(self.rt.jvm, args),
            Prim::ParseHttpRequest => self.una(self.rt.parse_http_request, args),
            Prim::SerializeHttpResponse => self.una(self.rt.serialize_http_response, args),
            Prim::HttpServerOpen if args.len() == 2 => {
                self.bin(self.rt.http_server_open_host, args)
            }
            Prim::HttpServerOpen => self.una(self.rt.http_server_open, args),
            Prim::HttpServerPort => self.una(self.rt.http_server_port, args),
            Prim::HttpServerAccept => self.una(self.rt.http_server_accept, args),
            Prim::HttpServerRespond => self.bin(self.rt.http_server_respond, args),
            Prim::HttpServerClose => self.una(self.rt.http_server_close, args),
            Prim::HttpServerStop => self.una(self.rt.http_server_stop, args),
            Prim::ProcessStopHandler => Ok(self.call0(self.rt.process_stop_handler)),
            Prim::ProcessStopRequested => Ok(self.call0(self.rt.process_stop_requested)),
            Prim::Transient => self.una(self.rt.transient, args),
            Prim::PersistentBang => self.una(self.rt.persistent_bang, args),
            Prim::ConjBang => self.bin(self.rt.conj_bang, args),
            Prim::AssocBang => self.tern(self.rt.assoc_bang, args),
            Prim::DissocBang => self.bin(self.rt.dissoc_bang, args),
            other => Err(single_d(format!(
                "primitiva {other:?} sem chamada de runtime (bug do compilador)"
            ))),
        }
    }

    /// Lowers one string-builder operation to its runtime entry (#324).
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    fn gen_builder_call(&mut self, op: BuilderOp, args: &[Ast]) -> Result<CValue, Diagnostic> {
        match op {
            BuilderOp::New => self.una(self.rt.sb_new, args),
            BuilderOp::Append => self.bin(self.rt.sb_append, args),
            BuilderOp::Delete => self.bin(self.rt.sb_delete, args),
            BuilderOp::Resize => self.bin(self.rt.sb_resize, args),
            BuilderOp::ToString => self.una(self.rt.sb_to_string, args),
            BuilderOp::Length => self.una(self.rt.sb_length, args),
            BuilderOp::Capacity => self.una(self.rt.sb_capacity, args),
            BuilderOp::BuilderP => self.una(self.rt.sbp, args),
        }
    }
}
