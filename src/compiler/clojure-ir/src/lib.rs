//! Backend-neutral control-flow IR for optional compiler-owned optimization.
//!
//! The crate receives semantically analyzed operations through [`FunctionBuilder`],
//! verifies explicit control flow, representations, effects, and safepoint root
//! plans, then applies deterministic conservative passes. It contains no Cranelift
//! types; final machine lowering remains owned by `clojure-codegen`.

mod analysis;
mod argv_clears;
mod builder;
mod core_fast;
mod double_flow;
mod double_op;
mod exceptions;
mod facts;
mod inline;
mod inline_op;
mod invariant_params;
mod invariant_version;
mod jump_thread;
mod loop_shape;
mod loop_version;
mod model;
mod passes;
mod print;
mod print_program;
mod private_entries;
mod program;
mod record_factory;
mod region_prune;
mod root_clears;
mod root_placement;
mod root_stores;
mod runtime_table;
mod scalar_replace;
mod sccp;
mod sccp_apply;
mod sccp_induction;
mod sccp_transfer;
mod slot_coloring;
mod slow_paths;
mod ssa_copy;
mod strength_reduce;
mod tag_version;
mod unbox_doubles;
mod vector_reads;
mod verify;
mod verify_dispatch;
mod verify_double;
mod verify_module;
mod verify_regions;

pub use analysis::{compute_liveness, plan_roots, Liveness};
pub use builder::FunctionBuilder;
pub use core_fast::CoreFastOp;
pub use double_flow::DIVIDE_DOUBLE;
pub use double_op::{DoubleCmp, DoubleOp, NumberOperator};
pub use exceptions::{Invoke, Region, RegionId};
pub use facts::{DesiredRepresentation, Fact, Interval, TypeSet, FIXNUM_MAX, FIXNUM_MIN};
pub use inline::{inline_leaf_calls, CALLER_BUDGET, LEAF_BUDGET};
pub use inline_op::InlineOp;
pub use invariant_params::forward_invariant_parameters;
pub use invariant_version::version_invariant_reads;
pub use jump_thread::thread_jumps;
pub use loop_version::version_counted_loops;
pub use model::{
    BinaryOp, Block, BlockId, BlockParam, Constant, Effects, Function, GuardKind, Instruction,
    InstructionKind, Representation, Terminator, TypeTestKind, UnaryOp, ValueId, VECTOR_OF_MAX,
};
pub use passes::{run_safe_pipeline, run_safe_pipeline_observed, PassObserver, PassReport};
pub use print::print_module;
pub use private_entries::add_private_entries;
pub use program::{
    Arity, ConstId, DispatchTarget, FunctionAbi, FunctionId, GlobalId, HeapConstant, MethodEntry,
    Module, PoolItem,
};
pub use record_factory::record_factories;
pub use runtime_table::{verify_runtime_calls, RuntimeDescriptor, RuntimeTable};
pub use scalar_replace::replace_scalars;
pub use sccp::{analyze, Facts};
pub use sccp_apply::{propagate_facts, verify_facts, FactReport};
pub use slow_paths::may_be_boxed_numbers;
pub use strength_reduce::reduce_derived_indices;
pub use tag_version::version_fixnum_regions;
pub use unbox_doubles::unbox_doubles;
pub use verify::{verify_function, VerifyError, VerifyOptions};
pub use verify_module::verify_module;
