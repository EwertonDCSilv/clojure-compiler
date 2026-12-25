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
}

/// The rows of `table`, skipping `#` comments.
///
/// # Errors
///
/// The offending line, when a row has an unknown kind, a missing column or
/// a C type outside [`AbiType`].
pub(crate) fn parse(table: &'static str) -> Result<Vec<AbiEntry>, String> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| parse_row(line).ok_or_else(|| format!("linha inválida da ABI: {line}")))
        .collect()
}

/// One table row, or `None` when it is malformed.
fn parse_row(line: &'static str) -> Option<AbiEntry> {
    let [kind, symbol, c_type, c_suffix] = line.split('\t').collect::<Vec<_>>()[..] else {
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
    Some(AbiEntry {
        symbol,
        c_type,
        c_suffix,
        item,
    })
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
