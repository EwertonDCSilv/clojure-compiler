//! The runtime ABI table (#1209, D17): the single source of the C runtime
//! entry points and data objects that generated code imports.
//!
//! `runtime/abi.tsv` lists each import with its C types, in declaration
//! order. `make runtime-abi` renders the same table as the C prototypes of
//! `runtime/01_abi.c`, so the C compiler rejects a runtime definition that
//! disagrees with it; [`Imports::declare`] declares the Cranelift imports from
//! it. Neither side keeps a second copy of a signature.
//!
//! INVARIANT: the declaration order is the table order. Object symbols are
//! added as they are declared, so reordering the table changes the emitted
//! object even when no signature changes.

use cranelift_codegen::ir::{types, AbiParam, Signature};
use cranelift_module::{DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use std::collections::HashMap;

/// The ABI table, generated into `runtime/01_abi.c` by `make runtime-abi`.
pub(crate) const ABI_TABLE: &str = include_str!("../../runtime/abi.tsv");

/// The machine class of one C type at the ABI boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AbiType {
    /// A 64-bit word: `Value`, `int64_t`, `long` or `uintptr_t`.
    Word,
    /// A C `int`.
    Int32,
    /// A pointer, the target's pointer type.
    Pointer,
}

/// Whether a runtime function can allocate on the GC heap or collect: the
/// `gc` column of [`ABI_TABLE`], derived from the runtime's call graph and
/// checked by `make runtime-abi` (#1263).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GcEffect {
    /// `alloc`: generated code must root every live heap value across a call.
    Alloc,
    /// `noalloc`: a call cannot move the collector, so unrooted values that
    /// are live across it stay valid.
    NoAlloc,
}

/// The throw, I/O and state effects of a runtime function: the `effects`
/// column of [`ABI_TABLE`], derived from the runtime's call graph and checked
/// by `make runtime-abi` (#502, D51). A lower bound: the mutation of a heap
/// object that the function receives is not derived, so callers declare it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CallEffects {
    /// `throw`: the call can raise a Clojure exception.
    pub(crate) throws: bool,
    /// `io`: the call can perform I/O.
    pub(crate) io: bool,
    /// `state`: the call can read or write runtime state that programs
    /// observe, such as vars, hooks or the gensym counter.
    pub(crate) state: bool,
}

/// The names of the `effects` column, in their required order.
const CALL_EFFECT_NAMES: [&str; 3] = ["throw", "io", "state"];

/// What one table row declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AbiItem {
    /// A function with its parameter and return classes.
    Function {
        /// The parameter classes, in order.
        params: Vec<AbiType>,
        /// The return class; `None` for `void`.
        returns: Option<AbiType>,
    },
    /// A data object; `writable` unless its C type is `const`.
    Data {
        /// Whether generated code may store into it.
        writable: bool,
    },
}

/// One row of [`ABI_TABLE`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AbiEntry {
    /// The C symbol.
    pub(crate) symbol: &'static str,
    /// The C type: a function's return type or a data object's type.
    pub(crate) c_type: &'static str,
    /// A function's C parameter list, or a data object's array suffix.
    pub(crate) c_suffix: &'static str,
    /// The declared item.
    pub(crate) item: AbiItem,
    /// A function's GC effect; `None` for a data object.
    pub(crate) gc: Option<GcEffect>,
    /// A function's throw, I/O and state effects; `None` for a data object.
    pub(crate) effects: Option<CallEffects>,
}

/// The rows of `table`, skipping `#` comments.
///
/// # Errors
///
/// The offending line, when a row has an unknown kind, a missing column, a
/// C type outside [`AbiType`], or a GC or call effect that does not fit its
/// kind.
pub(crate) fn parse(table: &'static str) -> Result<Vec<AbiEntry>, String> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| parse_row(line).ok_or_else(|| format!("linha inválida da ABI: {line}")))
        .collect()
}

/// One table row, or `None` when it is malformed.
fn parse_row(line: &'static str) -> Option<AbiEntry> {
    let [kind, symbol, c_type, c_suffix, gc, effects] = line.split('\t').collect::<Vec<_>>()[..]
    else {
        return None;
    };
    let item = match kind {
        "fn" => AbiItem::Function {
            params: parameter_types(c_suffix)?,
            returns: (c_type != "void").then(|| abi_type(c_type)).flatten(),
        },
        "data" => AbiItem::Data {
            writable: !c_type.starts_with("const "),
        },
        _ => return None,
    };
    if matches!(&item, AbiItem::Function { returns: None, .. }) && c_type != "void" {
        return None;
    }
    let gc = parse_gc_effect(&item, gc)?;
    let effects = parse_call_effects(&item, effects)?;
    Some(AbiEntry {
        symbol,
        c_type,
        c_suffix,
        item,
        gc,
        effects,
    })
}

/// The GC effect of column `text` for `item`: `alloc` or `noalloc` for a
/// function, `-` for a data object; the outer `None` rejects any other.
fn parse_gc_effect(item: &AbiItem, text: &str) -> Option<Option<GcEffect>> {
    match (item, text) {
        (AbiItem::Function { .. }, "alloc") => Some(Some(GcEffect::Alloc)),
        (AbiItem::Function { .. }, "noalloc") => Some(Some(GcEffect::NoAlloc)),
        (AbiItem::Data { .. }, "-") => Some(None),
        _ => None,
    }
}

/// The call effects of column `text` for `item`: `none` or a list such as
/// `throw,state` for a function, `-` for a data object; the outer `None`
/// rejects any other.
fn parse_call_effects(item: &AbiItem, text: &str) -> Option<Option<CallEffects>> {
    match item {
        AbiItem::Data { .. } => (text == "-").then_some(None),
        AbiItem::Function { .. } if text == "none" => Some(Some(CallEffects::default())),
        AbiItem::Function { .. } => call_effect_list(text).map(Some),
    }
}

/// The effects of a non-empty, comma-separated list of [`CALL_EFFECT_NAMES`]
/// in their order, each at most once; `None` for any other text.
fn call_effect_list(text: &str) -> Option<CallEffects> {
    let mut present = [false; 3];
    let mut next = 0;
    for name in text.split(',') {
        let at = CALL_EFFECT_NAMES.iter().position(|known| *known == name)?;
        if at < next {
            return None;
        }
        present[at] = true;
        next = at + 1;
    }
    let [throws, io, state] = present;
    Some(CallEffects { throws, io, state })
}

/// The GC effect of runtime function `symbol` in [`ABI_TABLE`], or `None`
/// for a data object or a symbol the table does not list. Parses the table:
/// O(rows) per call, for debug assertions and tests.
pub(crate) fn gc_effect(symbol: &str) -> Option<GcEffect> {
    let entries = parse(ABI_TABLE).ok()?;
    entries.into_iter().find(|entry| entry.symbol == symbol)?.gc
}

/// The classes of a C parameter list such as `const char *p, long len`.
fn parameter_types(list: &str) -> Option<Vec<AbiType>> {
    if list == "void" {
        return Some(Vec::new());
    }
    list.split(',')
        .map(|param| abi_type(parameter_type(param)))
        .collect()
}

/// The type of one parameter declaration: the text before its name.
fn parameter_type(param: &str) -> &str {
    let param = param.trim();
    let name_start = param
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map_or(0, |at| at + 1);
    param[..name_start].trim()
}

/// The ABI class of C type `c_type`, or `None` for a type the table does
/// not admit.
fn abi_type(c_type: &str) -> Option<AbiType> {
    if c_type.ends_with('*') {
        return Some(AbiType::Pointer);
    }
    match c_type {
        "Value" | "int64_t" | "long" | "uintptr_t" => Some(AbiType::Word),
        "int" => Some(AbiType::Int32),
        _ => None,
    }
}

/// The Cranelift ids of the declared imports, by symbol.
pub(crate) struct Imports {
    functions: HashMap<&'static str, FuncId>,
    data: HashMap<&'static str, DataId>,
}

impl Imports {
    /// Declares every entry of [`ABI_TABLE`] in `module`, in table order,
    /// with `pointer` as the pointer type.
    ///
    /// # Panics
    ///
    /// When the table does not parse or the module rejects a declaration;
    /// the table is a compile-time constant that the unit tests parse and
    /// declare.
    pub(crate) fn declare(module: &mut ObjectModule, pointer: types::Type) -> Self {
        // INVARIANT: the shipped table parses (runtime_abi tests).
        let entries = parse(ABI_TABLE).expect("runtime/abi.tsv parses");
        let mut imports = Imports {
            functions: HashMap::new(),
            data: HashMap::new(),
        };
        for entry in entries {
            imports.declare_entry(module, pointer, &entry);
        }
        imports
    }

    /// Declares one entry as an import.
    fn declare_entry(&mut self, module: &mut ObjectModule, pointer: types::Type, entry: &AbiEntry) {
        // INVARIANT: each symbol occurs once in the table, so the module
        // never sees a conflicting redeclaration.
        match &entry.item {
            AbiItem::Function { params, returns } => {
                let signature = signature(module, pointer, params, *returns);
                let id = module
                    .declare_function(entry.symbol, Linkage::Import, &signature)
                    .expect("runtime import declares");
                self.functions.insert(entry.symbol, id);
            }
            AbiItem::Data { writable } => {
                let id = module
                    .declare_data(entry.symbol, Linkage::Import, *writable, false)
                    .expect("runtime data import declares");
                self.data.insert(entry.symbol, id);
            }
        }
    }

    /// The id of function `symbol`.
    ///
    /// # Panics
    ///
    /// When the table does not list it; `declare_runtime` names only listed
    /// symbols, which its unit test checks.
    pub(crate) fn function(&self, symbol: &str) -> FuncId {
        self.functions[symbol]
    }

    /// The id of data object `symbol`.
    ///
    /// # Panics
    ///
    /// As [`Imports::function`].
    pub(crate) fn data(&self, symbol: &str) -> DataId {
        self.data[symbol]
    }
}

/// The Cranelift signature of a function with the given classes.
fn signature(
    module: &ObjectModule,
    pointer: types::Type,
    params: &[AbiType],
    returns: Option<AbiType>,
) -> Signature {
    let lower = |class: AbiType| match class {
        AbiType::Word => types::I64,
        AbiType::Int32 => types::I32,
        AbiType::Pointer => pointer,
    };
    let mut signature = module.make_signature();
    signature
        .params
        .extend(params.iter().map(|&class| AbiParam::new(lower(class))));
    signature
        .returns
        .extend(returns.map(|class| AbiParam::new(lower(class))));
    signature
}
