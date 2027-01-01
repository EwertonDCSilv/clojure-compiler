//! Core identifiers, effects, values, instructions, and CFG containers.

use crate::{
    ConstId, CoreFastOp, DispatchTarget, DoubleCmp, DoubleOp, FunctionAbi, FunctionId, GlobalId,
    InlineOp, Invoke, MethodEntry, NumberOperator, Region, RegionId,
};
use clojure_span::Span;
use std::collections::{BTreeMap, BTreeSet};

/// Stable function-local basic-block identifier.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BlockId(pub u32);

/// Stable function-local single-definition value identifier.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ValueId(pub u32);

/// Conservative runtime representation evidence attached to a value.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Representation {
    /// A tagged value whose more precise representation is unknown.
    UnknownTagged,
    /// A tagged fixnum.
    FixnumTagged,
    /// An unboxed signed fixnum payload, legal only inside a function.
    FixnumUnboxed,
    /// An unboxed IEEE-754 double, legal only inside a function (#1488):
    /// never a root, never a tagged operand.
    DoubleUnboxed,
    /// One of the immediate tagged booleans.
    BooleanImmediate,
    /// The immediate tagged `nil` value.
    NilImmediate,
    /// A managed heap reference.
    HeapReference,
    /// A tagged callable value.
    CallableTagged,
    /// The dynamic state saved before a `try` region: never a Clojure value.
    State,
}

impl Representation {
    /// Returns whether the value may need a shadow-stack root at a safepoint.
    pub fn is_heap_capable(self) -> bool {
        matches!(
            self,
            Self::UnknownTagged | Self::HeapReference | Self::CallableTagged
        )
    }

    /// Computes the conservative representation accepted by a CFG merge.
    pub fn join(self, other: Self) -> Self {
        if self == other {
            self
        } else if matches!(self, Self::FixnumTagged | Self::FixnumUnboxed)
            && matches!(other, Self::FixnumTagged | Self::FixnumUnboxed)
        {
            Self::FixnumTagged
        } else {
            Self::UnknownTagged
        }
    }
}

/// Orthogonal instruction-effect flags.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Effects(u8);

impl Effects {
    /// Reads mutable runtime or dynamic state.
    pub const READS_STATE: Self = Self(1 << 0);
    /// Writes mutable runtime or dynamic state.
    pub const WRITES_STATE: Self = Self(1 << 1);
    /// May allocate a managed object.
    pub const MAY_ALLOCATE: Self = Self(1 << 2);
    /// May invoke the collector.
    pub const MAY_SAFEPOINT: Self = Self(1 << 3);
    /// May transfer control through the runtime exception path.
    pub const MAY_THROW: Self = Self(1 << 4);
    /// May perform externally observable I/O.
    pub const MAY_PERFORM_IO: Self = Self(1 << 5);

    /// No observable effects.
    pub const fn none() -> Self {
        Self(0)
    }

    /// Combines two effect sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns whether every flag is absent.
    pub const fn is_pure(self) -> bool {
        self.0 == 0
    }

    /// Returns whether every flag of `other` is present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns whether this instruction can trigger a GC safepoint.
    pub const fn may_safepoint(self) -> bool {
        self.0 & Self::MAY_SAFEPOINT.0 != 0
    }

    /// Returns the stable raw flag bits for deterministic diagnostics.
    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// Literal value represented directly in optimization IR.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Constant {
    /// Signed untagged fixnum payload.
    Fixnum(i64),
    /// Boolean immediate.
    Boolean(bool),
    /// Nil immediate.
    Nil,
    /// The IEEE-754 bits of an unboxed double (#1488).
    Double(u64),
}

impl Constant {
    /// Returns the representation implied by this literal.
    pub fn representation(&self) -> Representation {
        match self {
            Self::Fixnum(_) => Representation::FixnumTagged,
            Self::Boolean(_) => Representation::BooleanImmediate,
            Self::Nil => Representation::NilImmediate,
            Self::Double(_) => Representation::DoubleUnboxed,
        }
    }
}

/// Pure unary scalar operations accepted by the initial optimizer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UnaryOp {
    /// Checked fixnum increment.
    Inc,
    /// Checked fixnum decrement.
    Dec,
    /// Clojure truthiness negation.
    Not,
}

/// Pure scalar binary operations accepted by the initial optimizer.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BinaryOp {
    /// Checked fixnum addition.
    Add,
    /// Checked fixnum subtraction.
    Sub,
    /// Checked fixnum multiplication.
    Mul,
    /// Structural equality for immediate constants.
    Equal,
    /// Signed fixnum comparison.
    LessThan,
    /// Signed fixnum comparison.
    LessThanOrEqual,
    /// Signed fixnum comparison.
    GreaterThan,
    /// Signed fixnum comparison.
    GreaterThanOrEqual,
}

/// Runtime guard kinds whose slow path remains observable.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GuardKind {
    /// Require a tagged fixnum.
    IsFixnum,
    /// Require a callable tagged value.
    IsCallable,
}

/// Object types that an inline type test accepts (#1441). The final lowering
/// owns the type bytes of each test.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TypeTestKind {
    /// A persistent vector (`__cljn-persistent-vector?`).
    PersistentVector,
    /// A host object (`__cljn-host-object?`).
    HostObject,
    /// A map or a record (`map?`).
    Map,
    /// A fixnum, which only loop versioning emits (#1164): a tag-bit test,
    /// no object type.
    Fixnum,
    /// A boxed double, which only the versioning of loops on their unboxed
    /// invariants emits (#1529): the pointer guard and the `T_FLOAT` type.
    Double,
}

/// The most items of a [`InstructionKind::VectorOf`]: the width of the tail
/// node of a persistent vector.
///
/// ABI: matches `VWIDTH` in runtime/00_types.c, which `cljn_vec_of` checks.
pub const VECTOR_OF_MAX: usize = 32;

/// Operation payload independent of result, representation, effects, and span.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum InstructionKind {
    /// Produce a literal.
    Constant(Constant),
    /// Copy a value.
    Copy(ValueId),
    /// Apply a unary scalar operation.
    Unary {
        /// Selected operation.
        op: UnaryOp,
        /// Operand.
        value: ValueId,
    },
    /// Apply a binary scalar operation.
    Binary {
        /// Selected operation.
        op: BinaryOp,
        /// Left operand.
        left: ValueId,
        /// Right operand.
        right: ValueId,
    },
    /// Check a runtime representation before a preserved slow path.
    Guard {
        /// Guard condition.
        kind: GuardKind,
        /// Value being checked.
        value: ValueId,
    },
    /// Test whether a tagged value is an object of the types of `kind`. Pure,
    /// with an immediate boolean result; every immediate value answers
    /// `false`.
    TypeTest {
        /// The accepted object types.
        kind: TypeTestKind,
        /// The tagged value tested.
        value: ValueId,
    },
    /// Call a runtime ABI symbol with explicitly declared effects.
    RuntimeCall {
        /// Stable imported symbol.
        symbol: String,
        /// Eager argument values.
        arguments: Vec<ValueId>,
    },
    /// Store a heap-capable live value in an assigned root slot.
    RootStore {
        /// Value made visible to the collector.
        value: ValueId,
        /// Fixed function-local root slot.
        slot: u32,
    },
    /// Store a heap-capable value in its root slot only on the slow path of
    /// the checked operation that follows it (D60 of #510): a checked `Unary`
    /// or `Binary`, or a `CoreFast` that may call (#1455). The fast path
    /// writes nothing, so after the operation the slot is not known to hold
    /// the value.
    SlowPathRootStore {
        /// Value made visible to the collector on the slow path.
        value: ValueId,
        /// Fixed function-local root slot.
        slot: u32,
    },
    /// Store nil in root slot `slot`, whose value is dead at the safepoint
    /// that follows, so the collector does not retain it (#1457).
    RootClear {
        /// Fixed function-local root slot.
        slot: u32,
    },
    /// Store nil in root slot `slot` only on the slow path of the checked
    /// operation that follows it (#1457), as `SlowPathRootStore` stores a
    /// value. The fast path writes nothing, so after the operation the slot
    /// may still hold its value.
    SlowPathRootClear {
        /// Fixed function-local root slot.
        slot: u32,
    },
    /// Store nil in word `word` of the generic entry's `argv` (#1514): every
    /// argument that the caller roots through that word is dead at each later
    /// safepoint, so the caller's frame no longer keeps it alive. Only a
    /// tagged function, whose generic entry consumes its `argv` (#1510), and
    /// only for a word below the fixed arity of every method reaching it.
    ArgvClear {
        /// Index of the cleared `argv` word.
        word: u32,
    },
    /// Materialize a heap constant of the module pool.
    LoadConstant(ConstId),
    /// Read a top-level `def` global.
    GlobalRead(GlobalId),
    /// Initialize a top-level `def` global with a tagged value.
    GlobalDefine {
        /// Global being defined.
        global: GlobalId,
        /// Its tagged value.
        value: ValueId,
    },
    /// Read capture `index` of the running closure `closure` (the `self` entry
    /// parameter).
    Capture {
        /// The closure whose captures are read.
        closure: ValueId,
        /// Zero-based capture index, below the function's `captures`.
        index: u32,
    },
    /// The function value of a tagged function without captures.
    FunctionRef(FunctionId),
    /// Allocate a closure of a tagged `function` over `captures`, one per
    /// declared capture.
    MakeClosure {
        /// Function whose generic entry the closure calls.
        function: FunctionId,
        /// Captured tagged values, in capture order.
        captures: Vec<ValueId>,
    },
    /// Direct call: the generic entry of a tagged function, whose arity check
    /// stays at run time, or the exact parameters of a private entry.
    Call {
        /// Called function.
        callee: FunctionId,
        /// Arguments in evaluation order.
        arguments: Vec<ValueId>,
    },
    /// A vector of one to [`VECTOR_OF_MAX`] `items` (#1458): the final lowering
    /// spills them into consecutive shadow-stack slots, which root them, and
    /// calls `cljn_vec_of`, which copies them into the tail node of one new
    /// vector, as the direct path does.
    VectorOf {
        /// Tagged items in order.
        items: Vec<ValueId>,
    },
    /// The primitive `op` with an inline fast path (#1456, D66): the final
    /// lowering computes the result inline when the operands allow it and
    /// otherwise makes the runtime call of [`InlineOp::slow_symbol`], whose
    /// effects the instruction declares.
    InlineCall {
        /// The primitive.
        op: InlineOp,
        /// Tagged arguments in evaluation order.
        arguments: Vec<ValueId>,
    },
    /// Direct call of the compiled-core arity `op` (#1455, D65), whose final
    /// lowering computes the result inline when the operands allow it and
    /// otherwise calls the generic entry of `callee`, as `Call` does. A pure
    /// `op` never calls.
    CoreFast {
        /// The fast operation.
        op: CoreFastOp,
        /// The compiled-core function called on the slow path.
        callee: FunctionId,
        /// Tagged arguments in evaluation order.
        arguments: Vec<ValueId>,
    },
    /// Indirect call of a tagged value through the generic callable ABI.
    CallValue {
        /// Called value.
        callee: ValueId,
        /// Tagged arguments in evaluation order.
        arguments: Vec<ValueId>,
    },
    /// `apply`: call `callee` with `fixed` followed by the elements of `sequence`.
    Apply {
        /// Called value.
        callee: ValueId,
        /// Leading tagged arguments.
        fixed: Vec<ValueId>,
        /// Sequence spread after them.
        sequence: ValueId,
    },
    /// The unboxed double of the tagged number `value` (#1488): a fixnum
    /// converted, a boxed double read inline, any other number converted by
    /// the runtime on the slow path, where a non-number throws as `op` does.
    DoubleUnbox {
        /// The operator whose operand is converted.
        op: NumberOperator,
        /// The tagged operand.
        value: ValueId,
    },
    /// A new boxed double of the unboxed `value` (#1488), allocated inline
    /// with the runtime as the slow path.
    DoubleBox(ValueId),
    /// The IEEE-754 `op` of two unboxed doubles (#1488), unboxed, with no
    /// slow path: a division by zero gives ##Inf, ##-Inf or ##NaN (#1473).
    DoubleArith {
        /// The operation.
        op: DoubleOp,
        /// Left unboxed operand.
        left: ValueId,
        /// Right unboxed operand.
        right: ValueId,
    },
    /// The ordered comparison `op` of two unboxed doubles (#1488), an
    /// immediate boolean.
    DoubleCompare {
        /// The comparison.
        op: DoubleCmp,
        /// Left unboxed operand.
        left: ValueId,
        /// Right unboxed operand.
        right: ValueId,
    },
    /// Save the dynamic state that the landing of the region restores.
    SaveState(RegionId),
    /// Restore the dynamic state saved for `region`, first in its landing.
    RestoreState {
        /// Region whose state is restored.
        region: RegionId,
        /// The value of the region's `SaveState`.
        state: ValueId,
    },
}

impl InstructionKind {
    /// Visits every operand in deterministic source order.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Constant(_)
            | Self::LoadConstant(_)
            | Self::GlobalRead(_)
            | Self::FunctionRef(_)
            | Self::SaveState(_)
            | Self::RootClear { .. }
            | Self::SlowPathRootClear { .. }
            | Self::ArgvClear { .. } => Vec::new(),
            Self::Copy(value)
            | Self::Unary { value, .. }
            | Self::Guard { value, .. }
            | Self::TypeTest { value, .. }
            | Self::RootStore { value, .. }
            | Self::SlowPathRootStore { value, .. }
            | Self::GlobalDefine { value, .. }
            | Self::Capture { closure: value, .. }
            | Self::DoubleUnbox { value, .. }
            | Self::DoubleBox(value)
            | Self::RestoreState { state: value, .. } => vec![*value],
            Self::Binary { left, right, .. }
            | Self::DoubleArith { left, right, .. }
            | Self::DoubleCompare { left, right, .. } => vec![*left, *right],
            Self::RuntimeCall { arguments, .. }
            | Self::Call { arguments, .. }
            | Self::CoreFast { arguments, .. }
            | Self::InlineCall { arguments, .. }
            | Self::VectorOf { items: arguments }
            | Self::MakeClosure {
                captures: arguments,
                ..
            } => arguments.clone(),
            Self::CallValue { callee, arguments } => std::iter::once(*callee)
                .chain(arguments.iter().copied())
                .collect(),
            Self::Apply {
                callee,
                fixed,
                sequence,
            } => std::iter::once(*callee)
                .chain(fixed.iter().copied())
                .chain(std::iter::once(*sequence))
                .collect(),
        }
    }

    /// Whether the operation has an inline fast path and a slow path that
    /// alone may reach a safepoint: a `Unary`, a `Binary`, a `CoreFast`, an
    /// `InlineCall`, a `DoubleUnbox`, or a `DoubleBox`.
    /// Whether it reaches one at all is the instruction's `MAY_SAFEPOINT`.
    pub(crate) fn has_slow_path(&self) -> bool {
        matches!(
            self,
            Self::Unary { .. }
                | Self::Binary { .. }
                | Self::CoreFast { .. }
                | Self::InlineCall { .. }
                | Self::DoubleUnbox { .. }
                | Self::DoubleBox(_)
        )
    }

    /// Rewrites operands according to a canonical replacement map.
    pub fn rewrite_operands(&mut self, replacements: &BTreeMap<ValueId, ValueId>) {
        let resolve = |mut value: ValueId| {
            while let Some(next) = replacements.get(&value) {
                if *next == value {
                    break;
                }
                value = *next;
            }
            value
        };
        for value in self.operands_mut() {
            *value = resolve(*value);
        }
    }

    /// Every operand slot, in the order of [`Self::operands`].
    fn operands_mut(&mut self) -> Vec<&mut ValueId> {
        match self {
            Self::Constant(_)
            | Self::LoadConstant(_)
            | Self::GlobalRead(_)
            | Self::FunctionRef(_)
            | Self::SaveState(_)
            | Self::RootClear { .. }
            | Self::SlowPathRootClear { .. }
            | Self::ArgvClear { .. } => Vec::new(),
            Self::Copy(value)
            | Self::Unary { value, .. }
            | Self::Guard { value, .. }
            | Self::TypeTest { value, .. }
            | Self::RootStore { value, .. }
            | Self::SlowPathRootStore { value, .. }
            | Self::GlobalDefine { value, .. }
            | Self::Capture { closure: value, .. }
            | Self::DoubleUnbox { value, .. }
            | Self::DoubleBox(value)
            | Self::RestoreState { state: value, .. } => vec![value],
            Self::Binary { left, right, .. }
            | Self::DoubleArith { left, right, .. }
            | Self::DoubleCompare { left, right, .. } => vec![left, right],
            Self::RuntimeCall { arguments, .. }
            | Self::Call { arguments, .. }
            | Self::CoreFast { arguments, .. }
            | Self::InlineCall { arguments, .. }
            | Self::VectorOf { items: arguments }
            | Self::MakeClosure {
                captures: arguments,
                ..
            } => arguments.iter_mut().collect(),
            Self::CallValue { callee, arguments } => std::iter::once(callee)
                .chain(arguments.iter_mut())
                .collect(),
            Self::Apply {
                callee,
                fixed,
                sequence,
            } => std::iter::once(callee)
                .chain(fixed.iter_mut())
                .chain(std::iter::once(sequence))
                .collect(),
        }
    }
}

/// One ordered instruction in a basic block.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instruction {
    /// Optional produced SSA value.
    pub result: Option<ValueId>,
    /// Operation payload.
    pub kind: InstructionKind,
    /// Result representation, or `None` for result-less operations.
    pub representation: Option<Representation>,
    /// Explicit orthogonal effects.
    pub effects: Effects,
    /// Source span when failure or result is source-observable.
    pub span: Option<Span>,
}

/// Value accepted by a basic block from every predecessor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockParam {
    /// SSA value defined at block entry.
    pub value: ValueId,
    /// Required merged representation.
    pub representation: Representation,
}

/// Explicit basic-block terminator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Terminator {
    /// Transfer to one successor with block arguments.
    Branch {
        /// Successor block.
        target: BlockId,
        /// Values passed to successor parameters.
        arguments: Vec<ValueId>,
    },
    /// Conditional transfer with explicit arguments on both edges.
    CondBranch {
        /// Immediate or tagged condition.
        condition: ValueId,
        /// True successor.
        then_target: BlockId,
        /// Values passed on the true edge.
        then_arguments: Vec<ValueId>,
        /// False successor.
        else_target: BlockId,
        /// Values passed on the false edge.
        else_arguments: Vec<ValueId>,
    },
    /// Return a tagged ABI value.
    Return(ValueId),
    /// Throw a tagged value through the native exception mechanism.
    Throw(ValueId),
    /// Mark a path that cannot continue.
    Unreachable,
    /// Generic entry of a tagged function (D35 of #496): continue at the method
    /// whose arity accepts the received argument count, binding the arguments to
    /// its block parameters; with none, raise the runtime arity error.
    ArityDispatch(Vec<MethodEntry>),
    /// Generic entry of a protocol-method or multimethod stub: forward the
    /// received arguments to the runtime dispatcher and return its result.
    ForwardDispatch(DispatchTarget),
    /// A call with explicit normal and unwind successors (D38 of #497).
    Invoke(Box<Invoke>),
}

impl Terminator {
    /// Effects of the terminator itself: those of an invoke's call, none for
    /// any other terminator.
    pub fn effects(&self) -> Effects {
        match self {
            Self::Invoke(invoke) => invoke.effects,
            _ => Effects::none(),
        }
    }

    /// Returns successor blocks in deterministic edge order.
    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Self::Branch { target, .. } => vec![*target],
            Self::CondBranch {
                then_target,
                else_target,
                ..
            } => vec![*then_target, *else_target],
            Self::ArityDispatch(methods) => methods.iter().map(|method| method.target).collect(),
            Self::Invoke(invoke) => vec![invoke.normal, invoke.unwind],
            Self::Return(_) | Self::Throw(_) | Self::Unreachable | Self::ForwardDispatch(_) => {
                Vec::new()
            }
        }
    }

    /// Returns each edge that passes explicit arguments to its target's
    /// parameters, as `(target, arguments)`, in edge order: those of a branch
    /// or a conditional branch.
    pub fn argument_edges(&self) -> Vec<(BlockId, &[ValueId])> {
        match self {
            Self::Branch { target, arguments } => vec![(*target, arguments.as_slice())],
            Self::CondBranch {
                then_target,
                then_arguments,
                else_target,
                else_arguments,
                ..
            } => vec![
                (*then_target, then_arguments.as_slice()),
                (*else_target, else_arguments.as_slice()),
            ],
            _ => Vec::new(),
        }
    }

    /// Returns every value used by this terminator.
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::Branch { arguments, .. } => arguments.clone(),
            Self::CondBranch {
                condition,
                then_arguments,
                else_arguments,
                ..
            } => {
                let mut values = vec![*condition];
                values.extend(then_arguments);
                values.extend(else_arguments);
                values
            }
            Self::Return(value) | Self::Throw(value) => vec![*value],
            Self::Invoke(invoke) => invoke.operands(),
            Self::Unreachable | Self::ArityDispatch(_) | Self::ForwardDispatch(_) => Vec::new(),
        }
    }

    /// Rewrites every operand using canonical replacements.
    pub fn rewrite_operands(&mut self, replacements: &BTreeMap<ValueId, ValueId>) {
        let resolve = |mut value: ValueId| {
            while let Some(next) = replacements.get(&value) {
                if *next == value {
                    break;
                }
                value = *next;
            }
            value
        };
        match self {
            Self::Branch { arguments, .. } => {
                for value in arguments {
                    *value = resolve(*value);
                }
            }
            Self::CondBranch {
                condition,
                then_arguments,
                else_arguments,
                ..
            } => {
                *condition = resolve(*condition);
                for value in then_arguments.iter_mut().chain(else_arguments) {
                    *value = resolve(*value);
                }
            }
            Self::Return(value) | Self::Throw(value) => *value = resolve(*value),
            Self::Invoke(invoke) => {
                invoke.call.rewrite_operands(replacements);
                for value in invoke
                    .normal_arguments
                    .iter_mut()
                    .chain(&mut invoke.unwind_arguments)
                {
                    *value = resolve(*value);
                }
            }
            Self::Unreachable | Self::ArityDispatch(_) | Self::ForwardDispatch(_) => {}
        }
    }
}

/// One basic block with no implicit fallthrough.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    /// Stable block identifier.
    pub id: BlockId,
    /// Values defined at block entry.
    pub parameters: Vec<BlockParam>,
    /// Ordered operations.
    pub instructions: Vec<Instruction>,
    /// Required explicit terminator.
    pub terminator: Terminator,
    /// Innermost `try` region containing the block, if any.
    pub region: Option<RegionId>,
}

/// One backend-neutral function CFG.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Function {
    /// Stable linkage/debug name.
    pub name: String,
    /// Function entry block.
    pub entry: BlockId,
    /// Blocks in deterministic creation order.
    pub blocks: Vec<Block>,
    /// Representation of every defined value.
    pub representations: BTreeMap<ValueId, Representation>,
    /// Fixed root slot assigned to heap-capable values live across safepoints.
    pub root_slots: BTreeMap<ValueId, u32>,
    /// Direct callees whose generic entry takes the arguments in `argv`, which
    /// the caller pushes on the shadow stack (#1464), as
    /// [`crate::Module::argv_callees`] computes them. Root planning gives no
    /// slot to an argument of a `Call` of one of them that dies at the call.
    /// Empty, every direct call is planned as one to a private entry
    /// (ADR-0015), whose words nothing roots.
    pub argv_callees: BTreeSet<FunctionId>,
    /// Direct callees with a private entry, from [`crate::Module::private_callees`]
    /// (#512): each roots its own parameters, so root planning gives no slot to
    /// an argument of a `Call` of one of them that dies at the call.
    pub private_callees: BTreeSet<FunctionId>,
    /// Whether the generic entry stores nil in `argv` once it has bound the
    /// arguments (#1510), as [`crate::plan_roots`] decides: no value the
    /// caller roots through `argv` is live at a safepoint, and some safepoint
    /// is more than the slow path of checked arithmetic or of a double box.
    pub releases_argv: bool,
    /// The function's own index in its module, once the backend knows it, so
    /// root planning recognizes a call of itself (#1514); `None` before.
    pub own_id: Option<FunctionId>,
    /// Source form of the function; `None` for one the compiler synthesized.
    pub span: Option<Span>,
    /// Calling convention.
    pub abi: FunctionAbi,
    /// Number of values a closure of this function captures.
    pub captures: u32,
    /// `try` regions, outer before inner; [`RegionId`] indexes it.
    pub regions: Vec<Region>,
}

impl Function {
    /// Returns a block by ID.
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.iter().find(|block| block.id == id)
    }

    /// Returns a mutable block by ID.
    pub fn block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|block| block.id == id)
    }

    /// Returns the number of shadow-stack slots of the root frame: one more
    /// than the highest slot of `root_slots`, which values with disjoint
    /// lives may share (#1465), or zero without slots.
    pub fn root_frame_len(&self) -> usize {
        self.root_slots
            .values()
            .max()
            .map_or(0, |slot| *slot as usize + 1)
    }
}
