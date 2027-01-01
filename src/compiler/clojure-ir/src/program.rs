//! Whole-program entities: function, constant, and global identifiers, method
//! arities and dispatch, function ABI, the heap-constant pool, and [`Module`].
//!
//! A [`Module`] is self-contained (D37 of #496): it owns the constant pool, the
//! number of globals, the program entry, and every function in analyzer order, so
//! the verifier checks each reference and the printer shows them all.

use crate::{BlockId, Constant, Function, InstructionKind};
use std::collections::BTreeSet;

/// Index of a function in [`Module::functions`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FunctionId(pub u32);

/// Index of a heap constant in [`Module::constants`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ConstId(pub u32);

/// Index of a top-level `def` global, below [`Module::global_count`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GlobalId(pub u32);

/// Parameters accepted by one method: `fixed` positional ones, plus a rest
/// sequence when `variadic`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Arity {
    /// Positional parameters.
    pub fixed: u32,
    /// Whether the method also binds the remaining arguments as a sequence.
    pub variadic: bool,
}

impl Arity {
    /// A method of exactly `fixed` parameters.
    pub const fn fixed(fixed: u32) -> Self {
        Self {
            fixed,
            variadic: false,
        }
    }

    /// A method of `fixed` parameters and a rest sequence.
    pub const fn variadic(fixed: u32) -> Self {
        Self {
            fixed,
            variadic: true,
        }
    }

    /// Block parameters of the method entry: the positional ones and the rest.
    pub const fn parameter_count(self) -> usize {
        self.fixed as usize + self.variadic as usize
    }
}

/// One arm of [`crate::Terminator::ArityDispatch`]: calls whose argument count
/// `arity` accepts continue at `target`, whose parameters receive the arguments.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MethodEntry {
    /// Accepted arguments.
    pub arity: Arity,
    /// Method entry block.
    pub target: BlockId,
}

impl MethodEntry {
    /// The method of `arity` entered at `target`.
    pub const fn new(arity: Arity, target: BlockId) -> Self {
        Self { arity, target }
    }
}

/// Runtime dispatcher that a protocol method or multimethod stub forwards its
/// received arguments to (`Dispatch` of the analyzer).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum DispatchTarget {
    /// Protocol method `method_id`; `missing` prefixes the error raised when the
    /// first argument's type has no implementation.
    Protocol {
        /// Runtime protocol-method identifier.
        method_id: i64,
        /// Message prefix of the missing-implementation error.
        missing: String,
    },
    /// Multimethod `method_id`.
    Multi {
        /// Runtime multimethod identifier.
        method_id: i64,
    },
}

/// Calling convention of a function.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum FunctionAbi {
    /// The generic `(self, argc, argv)` callable entry or the program entry:
    /// every value crossing the boundary is tagged.
    #[default]
    Tagged,
    /// A compiler-private fixed-arity entry specializing the tagged function
    /// `of` (ADR-0015): its parameters and result may be unboxed, and it is
    /// reachable only by a direct call, never as a function value.
    Private {
        /// The tagged function this entry specializes.
        of: FunctionId,
    },
}

/// Element of a constant collection: an immediate or an earlier pool entry.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum PoolItem {
    /// Fixnum, boolean, or `nil`.
    Immediate(Constant),
    /// A heap constant that precedes the collection in the pool.
    Pooled(ConstId),
}

/// Literal that lives on the managed heap. [`crate::InstructionKind::LoadConstant`]
/// materializes it with the effects of the backend's constant cache (D36 of
/// #496): the evaluation that builds it allocates.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum HeapConstant {
    /// A boxed double, kept as its IEEE-754 bits so equal literals compare equal.
    Float(u64),
    /// A string.
    Str(String),
    /// A keyword, by its name without the colon.
    Keyword(String),
    /// A quoted symbol.
    Symbol(String),
    /// A vector of constants.
    Vector(Vec<PoolItem>),
    /// A set of constants.
    Set(Vec<PoolItem>),
    /// A map of constant keys to constant values, in literal order.
    Map(Vec<(PoolItem, PoolItem)>),
}

impl HeapConstant {
    /// The boxed double `value`.
    pub fn float(value: f64) -> Self {
        Self::Float(value.to_bits())
    }

    /// Pool entries referenced by the elements of a collection, in order.
    pub fn references(&self) -> Vec<ConstId> {
        let items: Vec<&PoolItem> = match self {
            Self::Vector(items) | Self::Set(items) => items.iter().collect(),
            Self::Map(entries) => entries.iter().flat_map(|(k, v)| [k, v]).collect(),
            Self::Float(_) | Self::Str(_) | Self::Keyword(_) | Self::Symbol(_) => Vec::new(),
        };
        items
            .into_iter()
            .filter_map(|item| match item {
                PoolItem::Pooled(id) => Some(*id),
                PoolItem::Immediate(_) => None,
            })
            .collect()
    }
}

/// Complete optimization module.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Module {
    /// Functions in deterministic analyzer order; [`FunctionId`] indexes it.
    pub functions: Vec<Function>,
    /// Heap-constant pool; [`ConstId`] indexes it.
    pub constants: Vec<HeapConstant>,
    /// Number of top-level `def` globals.
    pub global_count: u32,
    /// The function that runs the program's top-level forms, when the module
    /// is a whole program.
    pub main: Option<FunctionId>,
}

impl Module {
    /// Appends `function` and returns its identifier.
    pub fn add_function(&mut self, function: Function) -> FunctionId {
        self.functions.push(function);
        FunctionId(self.functions.len() as u32 - 1)
    }

    /// The function `id`, if it exists.
    pub fn function(&self, id: FunctionId) -> Option<&Function> {
        self.functions.get(id.0 as usize)
    }

    /// Returns the identifier of a pool entry equal to `constant`, appending it
    /// first when the pool has none.
    pub fn intern_constant(&mut self, constant: HeapConstant) -> ConstId {
        if let Some(index) = self.constants.iter().position(|entry| *entry == constant) {
            return ConstId(index as u32);
        }
        self.constants.push(constant);
        ConstId(self.constants.len() as u32 - 1)
    }

    /// The pool entry `id`, if it exists.
    pub fn constant(&self, id: ConstId) -> Option<&HeapConstant> {
        self.constants.get(id.0 as usize)
    }

    /// The direct callees of `function` whose entry is the generic tagged
    /// one, which takes the arguments in `argv` (#1464): the value of
    /// [`Function::argv_callees`]. A private entry (ADR-0015) is not one.
    pub fn argv_callees(&self, function: &Function) -> BTreeSet<FunctionId> {
        self.direct_callees(function, |abi| abi == FunctionAbi::Tagged)
    }

    /// The direct callees of `function` with a private entry (#512): the
    /// value of [`Function::private_callees`].
    pub fn private_callees(&self, function: &Function) -> BTreeSet<FunctionId> {
        self.direct_callees(function, |abi| abi != FunctionAbi::Tagged)
    }

    /// The direct callees of `function` whose ABI satisfies `accepts`.
    fn direct_callees(
        &self,
        function: &Function,
        accepts: impl Fn(FunctionAbi) -> bool,
    ) -> BTreeSet<FunctionId> {
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| match instruction.kind {
                InstructionKind::Call { callee, .. } => Some(callee),
                _ => None,
            })
            .filter(|callee| {
                self.function(*callee)
                    .is_some_and(|target| accepts(target.abi))
            })
            .collect()
    }
}
