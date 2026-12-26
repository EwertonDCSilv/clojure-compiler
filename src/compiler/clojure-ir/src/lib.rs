//! Backend-neutral control-flow IR for optional compiler-owned optimization.
//!
//! The crate receives semantically analyzed operations through [`FunctionBuilder`],
//! verifies explicit control flow, representations, effects, and safepoint root
//! plans, then applies deterministic conservative passes. It contains no Cranelift
//! types; final machine lowering remains owned by `clojure-codegen`.

mod analysis;
mod builder;
mod model;
mod passes;
mod print;
mod print_program;
mod program;
mod verify;
mod verify_dispatch;
mod verify_module;

pub use analysis::{compute_liveness, plan_roots, Liveness};
pub use builder::FunctionBuilder;
pub use model::{
    BinaryOp, Block, BlockId, BlockParam, Constant, Effects, Function, GuardKind, Instruction,
    InstructionKind, Representation, Terminator, UnaryOp, ValueId,
};
pub use passes::{run_safe_pipeline, run_safe_pipeline_observed, PassObserver, PassReport};
pub use print::print_module;
pub use program::{
    Arity, ConstId, DispatchTarget, FunctionAbi, FunctionId, GlobalId, HeapConstant, MethodEntry,
    Module, PoolItem,
};
pub use verify::{verify_function, VerifyError, VerifyOptions};
pub use verify_module::verify_module;
