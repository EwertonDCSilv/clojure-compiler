//! Catalog rows of the parameterized [`Prim`](clojure_analyzer::Prim)
//! families: one exhaustive `match` per family operation enum.

use super::Class::{Calls, Checked, Compute, Fatal, Io, Pure, Reads, State, Writes};
use super::{rt, shape, FastPath, PrimArity::*, PrimPath::*, Shape};
use clojure_analyzer::{BuilderOp, HostObjectOp, PrintOp, QueryOp, RefOp, RegexOp, StringOp};

/// The shape of `Prim::StringOp(op)`.
pub(super) fn string_op(op: StringOp) -> Shape {
    match op {
        StringOp::IndexOf => rt(Checked, 3, "cljn_str_index_of"),
        StringOp::StartsWith => rt(Checked, 2, "cljn_str_starts_with"),
        StringOp::EndsWith => rt(Checked, 2, "cljn_str_ends_with"),
        StringOp::Replace => rt(Compute, 3, "cljn_str_replace"),
        StringOp::Upper => rt(Compute, 1, "cljn_str_upper"),
        StringOp::Lower => rt(Compute, 1, "cljn_str_lower"),
        StringOp::Trim => rt(Compute, 2, "cljn_str_trim"),
        StringOp::Sub => rt(Compute, 3, "cljn_str_sub"),
        StringOp::Capitalize => rt(Compute, 1, "cljn_str_capitalize"),
        StringOp::FormatFloat => rt(Compute, 3, "cljn_str_format_float"),
    }
}

/// The shape of `Prim::Query(op)`.
///
/// One arm per [`QueryOp`], with no wildcard; being a declarative table, it is
/// exempt from the function length target.
pub(super) fn query(op: QueryOp) -> Shape {
    match op {
        QueryOp::FnP => rt(Pure, 1, "cljn_fnp"),
        QueryOp::SortedP => rt(Pure, 1, "cljn_sortedp"),
        QueryOp::SetP => rt(Pure, 1, "cljn_setp"),
        QueryOp::Satisfies => rt(Calls, 2, "cljn_satisfies"),
        QueryOp::GensymNext => rt(State, 0, "cljn_gensym_next"),
        QueryOp::RandomUuid => rt(Io, 0, "cljn_random_uuid"),
        QueryOp::UuidParse => rt(Compute, 1, "cljn_uuid_parse"),
        QueryOp::TypeKey => rt(Checked, 1, "cljn_type_key"),
        QueryOp::ClassCode => rt(Checked, 1, "cljn_class_code"),
        QueryOp::ZeroP => shape(
            Checked,
            Exact(1),
            Inline {
                fast: FastPath::ZeroTest,
                slow: &["cljn_zerop"],
            },
        ),
        QueryOp::Seq => rt(Calls, 1, "cljn_seq"),
        QueryOp::LazySeq => rt(Calls, 1, "cljn_lazy_seq"),
        QueryOp::LazyFilter => rt(Calls, 2, "cljn_lazy_filter"),
        QueryOp::LazyRange => rt(Calls, 3, "cljn_lazy_range"),
        QueryOp::ClassIsa => rt(State, 2, "cljn_class_isa"),
        QueryOp::MapEntry => rt(Compute, 2, "cljn_map_entry"),
        QueryOp::Identical => rt(Calls, 2, "cljn_identical"),
        QueryOp::PersistentVectorP => shape(
            Pure,
            Exact(1),
            Inline {
                fast: FastPath::TypeTest,
                slow: &[],
            },
        ),
        QueryOp::VecMeta => rt(Calls, 1, "cljn_vec_meta"),
        QueryOp::VecWithMeta => rt(Calls, 2, "cljn_vec_with_meta"),
        QueryOp::Subvec => rt(Calls, 3, "cljn_subvec"),
        QueryOp::BitAnd => rt(Compute, 2, "cljn_bit_and"),
        QueryOp::Bits => rt(Compute, 3, "cljn_bits"),
        QueryOp::LongOf => rt(Compute, 1, "cljn_long"),
        QueryOp::UncheckedLong => rt(Compute, 1, "cljn_unchecked_long"),
        QueryOp::UncheckedInt => rt(Compute, 1, "cljn_unchecked_int"),
        QueryOp::LongFromHalves => rt(Compute, 2, "cljn_long_from_halves"),
        QueryOp::BigIntParse => rt(Compute, 3, "cljn_bigint_parse"),
        QueryOp::IntegerToString => rt(Compute, 2, "cljn_integer_to_string"),
        QueryOp::PromotingArith => shape(
            Calls,
            Exact(3),
            Inline {
                fast: FastPath::FixnumArith,
                slow: &["cljn_promoting_arith"],
            },
        ),
        QueryOp::DoubleToInteger => rt(Compute, 2, "cljn_double_to_integer"),
        QueryOp::RatioPart => rt(Checked, 2, "cljn_ratio_part"),
        QueryOp::SortedEmptyBy => rt(Calls, 2, "cljn_sorted_empty_by"),
        QueryOp::SortedComparator => rt(Calls, 1, "cljn_sorted_comparator"),
        QueryOp::ToBigDec => rt(Compute, 1, "cljn_to_bigdec"),
        QueryOp::BigDecInteger => rt(Compute, 1, "cljn_bigdec_integer"),
        QueryOp::Math => rt(Io, 3, "cljn_math"),
        QueryOp::HashEq => rt(Calls, 3, "cljn_hasheq"),
        QueryOp::ProcessControl => rt(Fatal, 3, "cljn_process_control"),
        QueryOp::MultiMethod => rt(Calls, 2, "cljn_multi_method"),
        QueryOp::MultiDispatchFn => rt(Calls, 1, "cljn_multi_dispatch_fn"),
        QueryOp::MultiRecord => rt(Calls, 2, "cljn_multi_record"),
        QueryOp::MultiId => rt(Calls, 1, "cljn_multi_id"),
        QueryOp::SetNotFnHook => rt(State, 1, "cljn_set_not_fn_hook"),
        QueryOp::SetNoMethodHook => rt(State, 1, "cljn_set_no_method_hook"),
        QueryOp::SetCastHook => rt(State, 1, "cljn_set_cast_hook"),
        QueryOp::SetArityHook => rt(State, 1, "cljn_set_arity_hook"),
        QueryOp::SetMultiIsaHook => rt(State, 1, "cljn_set_multi_isa_hook"),
        QueryOp::SetStackOverflowHook => rt(Io, 1, "cljn_set_stack_overflow_hook"),
        QueryOp::SetReaderClass => rt(State, 2, "cljn_reader_class"),
        QueryOp::Capability => rt(Calls, 2, "cljn_capability"),
    }
}

/// The shape of `Prim::Ref(op)`.
pub(super) fn ref_op(op: RefOp) -> Shape {
    match op {
        RefOp::New => rt(State, 2, "cljn_ref_new"),
        RefOp::Get => rt(Calls, 1, "cljn_ref_get"),
        RefOp::Put => rt(Calls, 3, "cljn_ref_put"),
        RefOp::Kind => rt(Calls, 1, "cljn_ref_kind"),
        RefOp::Meta => rt(Calls, 1, "cljn_ref_meta"),
        RefOp::SetMeta => rt(Calls, 2, "cljn_ref_set_meta"),
        RefOp::Watches => rt(Calls, 1, "cljn_ref_watches"),
        RefOp::SetWatches => rt(Calls, 2, "cljn_ref_set_watches"),
    }
}

/// The shape of `Prim::Builder(op)`.
pub(super) fn builder(op: BuilderOp) -> Shape {
    match op {
        BuilderOp::New => rt(State, 1, "cljn_sb_new"),
        BuilderOp::Append => rt(State, 2, "cljn_sb_append"),
        BuilderOp::Delete => rt(State, 2, "cljn_sb_delete"),
        BuilderOp::Resize => rt(State, 2, "cljn_sb_resize"),
        BuilderOp::ToString => rt(State, 1, "cljn_sb_to_string"),
        BuilderOp::Length => rt(State, 1, "cljn_sb_length"),
        BuilderOp::Capacity => rt(State, 1, "cljn_sb_capacity"),
        BuilderOp::BuilderP => rt(Pure, 1, "cljn_sbp"),
    }
}

/// The shape of `Prim::HostObject(op)`.
pub(super) fn host_object(op: HostObjectOp) -> Shape {
    match op {
        HostObjectOp::New => rt(Calls, 2, "cljn_host_object_new"),
        HostObjectOp::Class => rt(Calls, 1, "cljn_host_object_class"),
        HostObjectOp::IsHost => shape(
            Pure,
            Exact(1),
            Inline {
                fast: FastPath::TypeTest,
                slow: &[],
            },
        ),
        // Neither allocates (`noalloc` in abi.tsv); a deftype field read and
        // its `set!` (#1387) keep their order through the state effects.
        HostObjectOp::Slot => rt(Reads, 2, "cljn_host_object_slot"),
        HostObjectOp::Set => rt(Writes, 3, "cljn_host_object_set"),
    }
}

/// The shape of `Prim::Regex(op)`.
pub(super) fn regex(op: RegexOp) -> Shape {
    match op {
        RegexOp::Compile => rt(Compute, 1, "cljn_regex_compile"),
        RegexOp::Find => rt(Calls, 3, "cljn_regex_find"),
        RegexOp::Matches => rt(Calls, 2, "cljn_regex_matches"),
        RegexOp::Slice => rt(Compute, 3, "cljn_regex_slice"),
        RegexOp::Next => rt(State, 2, "cljn_regex_next"),
    }
}

/// The shape of `Prim::PrintMethod(op)`.
pub(super) fn print_method(op: PrintOp) -> Shape {
    match op {
        PrintOp::SetHook => rt(State, 1, "cljn_print_set_hook"),
        PrintOp::Native => rt(Calls, 2, "cljn_print_native"),
    }
}
