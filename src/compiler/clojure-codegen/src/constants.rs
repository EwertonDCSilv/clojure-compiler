//! ABI tag constants shared with the C runtime, and collection of the
//! literal string/keyword constants a program references (materialized as
//! local object data by [`define_string_data`]).

use crate::diagnostics::single;
use clojure_analyzer::{Ast, Dispatch, HostObjectOp, Prim, Program, QueryOp};
use clojure_diagnostics::Diagnostics;
use cranelift_module::{DataDescription, DataId, Linkage, Module};
use cranelift_object::ObjectModule;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

// ABI: tagged constants must match runtime/00_types.c.
/// Tagged `nil` immediate.
///
/// ABI: `NIL` in runtime/00_types.c; low bits `010` mark a non-pointer immediate.
pub(crate) const NIL: i64 = 2;
/// Tagged `false` immediate. ABI: `FALSEV` in runtime/00_types.c.
pub(crate) const FALSEV: i64 = 6;
/// Tagged `true` immediate. ABI: `TRUEV` in runtime/00_types.c.
pub(crate) const TRUEV: i64 = 10;
/// The empty list `()`, an immediate. ABI: `EMPTY` in runtime/00_types.c.
pub(crate) const EMPTY: i64 = 18;
/// Object type tag of a cons cell (`Cons`). ABI: `T_CONS` in runtime/00_types.c.
pub(crate) const T_CONS: i64 = 2;
/// Byte offset of `Cons.tail`. ABI: the `Cons` layout in runtime/00_types.c,
/// checked there by `_Static_assert` (#1172).
pub(crate) const CONS_TAIL: i32 = 24;
/// Object type tag of a function (`Fn`). ABI: `T_FN` in runtime/00_types.c.
pub(crate) const T_FN: i64 = 3;
/// Byte offset of `Fn.code`, the generic entry address. ABI: the `Fn` layout
/// in runtime/00_types.c, checked there by `_Static_assert` (#1180).
pub(crate) const FN_CODE: i32 = 16;
/// Object type tag of a persistent vector (`PVec`), read from the object header by
/// inline `vector?` tests and vector fast paths. ABI: `T_VEC` in runtime/00_types.c.
pub(crate) const T_VEC: i64 = 5;
/// ABI: `T_TVEC` in runtime/00_types.c. TVec shares the indexed PVec fields.
pub(crate) const T_TVEC: i64 = 17;
/// Runtime tags that share the vector count, tail and trie layout.
pub(crate) const VECTOR_LAYOUT_TYPES: [i64; 2] = [T_VEC, T_TVEC];
/// ABI: map type tags `T_MAP`, `T_HMAP`, `T_SMAP` and `T_RECORD` in
/// runtime/00_types.c, the types `cljn_mapp` accepts: records are maps (#1231).
pub(crate) const MAP_TYPES: [i64; 4] = [6, 10, 15, 8];
/// Object type tag of a string (`Str`). ABI: `T_STR` in runtime/00_types.c.
pub(crate) const T_STR: i64 = 1;
/// Byte offset of `Obj.hash`, the 32-bit header word that a `T_STR` uses as its
/// UTF-16 unit cache (#1099). ABI: the `Obj` and `Str` layouts in
/// runtime/00_types.c, checked there by `_Static_assert`.
pub(crate) const OBJ_HASH: i32 = 4;
/// Byte offset of `Str.len`, the WTF-8 byte length of the text.
pub(crate) const STR_LEN: i32 = 16;
/// Byte offset of `Str.data`, the pointer to the text bytes.
pub(crate) const STR_DATA: i32 = 24;
/// Unit cache bit of a `T_STR` whose bytes are all ASCII, so byte `i` is UTF-16
/// unit `i`. ABI: `STR_UNITS_ASCII` in runtime/95_strings.c.
pub(crate) const STR_UNITS_ASCII: i64 = 0x4000_0000;
/// ABI: host-object type tag `T_HOST` in runtime/00_types.c.
pub(crate) const T_HOST: i64 = 28;
/// Object type tag of a boxed double, tested by inline double unboxing and
/// the IR's double type test (#1529). ABI: `T_FLOAT` in runtime/00_types.c.
pub(crate) const T_FLOAT: i64 = 23;

/// The object type tags an inline type-test primitive accepts, or `None` for a
/// primitive that is not one (#484). ABI: `map?` accepts the types of
/// `cljn_mapp`; see `runtime_calls/type_tests.rs`.
pub(crate) fn type_test_tags(prim: Prim) -> Option<&'static [i64]> {
    match prim {
        Prim::Query(QueryOp::PersistentVectorP) => Some(&[T_VEC]),
        Prim::HostObject(HostObjectOp::IsHost) => Some(&[T_HOST]),
        Prim::MapP => Some(&MAP_TYPES),
        _ => None,
    }
}
/// The object type tags of the IR's inline type test `kind` (#1441), the
/// same as those of its primitive in [`type_test_tags`].
pub(crate) fn ir_type_test_tags(kind: clojure_ir::TypeTestKind) -> &'static [i64] {
    match kind {
        clojure_ir::TypeTestKind::PersistentVector => &[T_VEC],
        clojure_ir::TypeTestKind::HostObject => &[T_HOST],
        clojure_ir::TypeTestKind::Map => &MAP_TYPES,
        clojure_ir::TypeTestKind::Double => &[T_FLOAT],
        // INVARIANT: `scalar::type_test` tests the tag bit of a fixnum test
        // and never asks for its object types.
        clojure_ir::TypeTestKind::Fixnum => &[],
    }
}
/// ABI: shadow-stack capacity in slots; matches `GC_STACK_CAP` in runtime/10_gc.c.
pub(crate) const GC_STACK_CAP: i64 = 1 << 22;
/// Number of slots in the runtime constant cache `cljn_const_cache`, which keeps
/// keyword and symbol literals built once per program. Literal sites beyond this
/// limit are built on every evaluation. ABI: `CONST_MAX` in runtime/10_gc.c.
pub(crate) const CONST_CACHE_MAX: usize = 8192;
/// Byte offset of `PVec.count`, the element count, read by inline `count` and
/// indexing fast paths.
///
/// ABI: the `PV_*` and `VNODE_SLOTS` offsets assume the 16-byte `Obj` header and
/// match the `PVec` and `VNode` layouts in runtime/00_types.c.
pub(crate) const PV_COUNT: i32 = 16;
/// Byte offset of `PVec.shift`, the bit shift of the trie root level.
pub(crate) const PV_SHIFT: i32 = 24;
/// Byte offset of `PVec.root`, the root `VNode` of the 32-way trie.
pub(crate) const PV_ROOT: i32 = 32;
/// Byte offset of `PVec.tail`, the node holding the last up to 32 elements.
pub(crate) const PV_TAIL: i32 = 40;
/// Byte offset of `PVec.tail_len`, the number of live elements in the tail.
pub(crate) const PV_TAILLEN: i32 = 48;
/// Byte offset of `VNode.slots`: the 16-byte object header followed by the 8-byte
/// `edit` ownership token.
pub(crate) const VNODE_SLOTS: i32 = 24;
/// Object type tag of a record (`Record`), read by the inline keyword read of
/// `(:k r)` (#1168). ABI: `T_RECORD` in runtime/00_types.c.
pub(crate) const T_RECORD: i64 = 8;
/// Byte offset of `Record.keys`, the vector of the declared field keywords,
/// or nil for a record without fields.
///
/// ABI: the `REC_*` offsets match the `Record` layout in runtime/00_types.c,
/// checked there by `_Static_assert` (#1168).
pub(crate) const REC_KEYS: i32 = 32;
/// Byte offset of `Record.n`, the number of declared fields.
pub(crate) const REC_N: i32 = 48;
/// Byte offset of `Record.vals`, the declared field values, in the order of
/// the keys.
pub(crate) const REC_VALS: i32 = 56;
/// Object type tag of an array map (`Map`), read by the inline keyword read
/// of `(:k m)` (#1168). ABI: `T_MAP` in runtime/00_types.c.
pub(crate) const T_MAP: i64 = 6;
/// Byte offset of `Map.n`, the number of entries of an array map.
///
/// ABI: the `MAP_*` offsets match the `Map` layout in runtime/00_types.c,
/// checked there by `_Static_assert` (#1168).
pub(crate) const MAP_N: i32 = 16;
/// Byte offset of `Map.kv`, the key-value pairs of an array map, in order.
pub(crate) const MAP_KV: i32 = 32;
/// Smallest fixnum payload, `-2^62`. Inline arithmetic falls back to the runtime
/// when a result leaves `FIX_MIN..=FIX_MAX`. ABI: `FIXNUM_MIN` in runtime/00_types.c.
pub(crate) const FIX_MIN: i64 = -(1 << 62);
/// Largest fixnum payload, `2^62 - 1`. ABI: `FIXNUM_MAX` in runtime/00_types.c.
pub(crate) const FIX_MAX: i64 = (1 << 62) - 1;
/// Largest Unicode code point; character literals never exceed it.
const MAX_CODE_POINT: i64 = 0x10FFFF;

/// The tagged immediate of the character with code point `cp`, or `None`
/// outside `0..=0x10FFFF` (#481).
///
/// ABI: matches `MK_CHAR(cp)` in runtime/00_types.c, `(cp << 3) | 4`.
pub(crate) fn char_immediate(cp: i64) -> Option<i64> {
    (0..=MAX_CODE_POINT).contains(&cp).then_some((cp << 3) | 4)
}

/// The immediate of `(char n)` when its single argument is a literal code point,
/// which is how the analyzer lowers a `\c` literal; `None` sends the call to the
/// runtime's `cljn_char` (#481).
pub(crate) fn char_literal(args: &[Ast]) -> Option<i64> {
    match args {
        [Ast::Int(cp)] => char_immediate(*cp),
        _ => None,
    }
}

/// ABI: `BYTE_TAG` in runtime/00_types.c; `MK_BYTE(n)` is
/// `((uint8_t)n << BYTE_PAYLOAD_SHIFT) | BYTE_TAG`.
const BYTE_TAG: i64 = 14;
/// ABI: payload shift of `MK_BYTE` in runtime/00_types.c.
const BYTE_PAYLOAD_SHIFT: i64 = 4;

/// The tagged immediates that Clojure `=` treats as equal to a fixnum literal
/// (#652): the fixnum itself and, inside `-128..=127`, the Byte of the same
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FixnumLiteralEquals {
    /// `MK_FIX(n)`.
    pub(crate) fixnum: i64,
    /// `MK_BYTE(n)`, or `None` when `n` is outside the Byte range.
    pub(crate) byte: Option<i64>,
}

/// The values equal to the fixnum literal `n`, or `None` when `n` is outside
/// the fixnum range.
///
/// INVARIANT: `cljn_equal_raw` returns true for a fixnum and another immediate
/// only when they are identical or the other is the Byte of the same value:
/// floats, characters and other immediates are unequal to a fixnum. A heap
/// object can be equal to one: a `clojure.lang.BigInt` of the same value
/// (ADR-0027 §4), so the lowering calls the runtime for heap operands.
/// ABI: matches `MK_FIX`, `MK_BYTE` and `cljn_equal_raw` in the C runtime.
pub(crate) fn fixnum_literal_equals(n: i64) -> Option<FixnumLiteralEquals> {
    if !(FIX_MIN..=FIX_MAX).contains(&n) {
        return None;
    }
    let byte = i8::try_from(n)
        .ok()
        .map(|b| (i64::from(b as u8) << BYTE_PAYLOAD_SHIFT) | BYTE_TAG);
    Some(FixnumLiteralEquals {
        fixnum: (n << 1) | 1,
        byte,
    })
}

/// Compiled-core functions that only call their function argument (#480).
///
/// INVARIANT: none of them returns, stores or passes on its function argument
/// except to another function of this list, so a capture-free `fn` literal
/// passed to one of them can be a shared constant without making its identity
/// observable. Limit: `reduce` hands its function to a user `IReduceInit`
/// object's own `reduce` method, which could retain it.
const CALLBACK_ONLY_CORE_FNS: [&str; 6] = [
    "clojure_core__reduce",
    "clojure_core__reduce-kv",
    "clojure_core__mapv",
    "clojure_core__filterv",
    "clojure_core__some",
    "clojure_core__every?",
];

/// Whether the direct callee `name` never exposes its function argument (#480).
pub(crate) fn hides_function_argument(name: &str) -> bool {
    CALLBACK_ONLY_CORE_FNS.contains(&name)
}

/// The kind of a named literal that shares a constant-cache slot (#472).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum NamedKind {
    /// A keyword literal such as `:a` or `:ns/a`.
    Keyword,
    /// A symbol literal such as `'a` or `'ns/a`.
    Symbol,
}

/// Program-wide allocation of `cljn_const_cache` slots.
///
/// Immediate-only vector literals get one slot per site (ADR-0009). Keyword and
/// symbol literals get one slot per distinct kind and text (#472), so every
/// evaluation of `:a` anywhere in the program loads the same object, as an
/// interned JVM keyword. A capture-free function value gets one slot per
/// generated function (#480). Allocation stops at [`CONST_CACHE_MAX`]; callers
/// then build the value at each evaluation instead.
#[derive(Default)]
pub(crate) struct ConstSites {
    next: Cell<u32>,
    named: RefCell<HashMap<(NamedKind, String), u32>>,
    functions: RefCell<HashMap<String, u32>>,
}

impl ConstSites {
    /// Reserves a fresh slot, or returns `None` when the cache is full.
    pub(crate) fn fresh(&self) -> Option<u32> {
        let id = self.next.get();
        if id as usize >= CONST_CACHE_MAX {
            return None;
        }
        self.next.set(id + 1);
        Some(id)
    }

    /// Returns the slot shared by every literal of `kind` spelled `name`,
    /// reserving it on first use; `None` when the cache is full.
    pub(crate) fn named(&self, kind: NamedKind, name: &str) -> Option<u32> {
        let key = (kind, name.to_string());
        if let Some(&id) = self.named.borrow().get(&key) {
            return Some(id);
        }
        let id = self.fresh()?;
        self.named.borrow_mut().insert(key, id);
        Some(id)
    }

    /// Returns the slot of the capture-free function value of the generated
    /// function `name`, shared by every use (#480); `None` when the cache is full.
    pub(crate) fn function(&self, name: &str) -> Option<u32> {
        if let Some(&id) = self.functions.borrow().get(name) {
            return Some(id);
        }
        let id = self.fresh()?;
        self.functions.borrow_mut().insert(name.to_string(), id);
        Some(id)
    }
}

/// Defines each distinct text of [`program_strings`] as local object data
/// `str<i>`, `i` the index of its first occurrence, and returns its data id
/// and byte length by text.
///
/// The bytes are length-delimited, not NUL-terminated; the empty text gets one
/// zero byte, since an object data item cannot be empty.
///
/// # Errors
///
/// A diagnostic when Cranelift rejects a declaration or definition.
pub(crate) fn define_string_data(
    module: &mut ObjectModule,
    program: &Program,
) -> Result<HashMap<String, (DataId, usize)>, Diagnostics> {
    define_strings(module, program_strings(program))
}

/// Defines one local data object per distinct text of `texts`, in order, and
/// returns each text's data id and byte length; an empty text gets one NUL
/// byte so its object is not empty.
///
/// # Errors
///
/// A declaration or definition the object module rejects.
pub(crate) fn define_strings(
    module: &mut ObjectModule,
    texts: Vec<String>,
) -> Result<HashMap<String, (DataId, usize)>, Diagnostics> {
    let mut data = HashMap::new();
    for (i, text) in texts.into_iter().enumerate() {
        if data.contains_key(&text) {
            continue;
        }
        let id = module
            .declare_data(&format!("str{i}"), Linkage::Local, false, false)
            .map_err(|e| single(format!("declare_data: {e}")))?;
        let bytes = if text.is_empty() {
            vec![0u8]
        } else {
            text.clone().into_bytes()
        };
        let mut description = DataDescription::new();
        description.define(bytes.into_boxed_slice());
        module
            .define_data(id, &description)
            .map_err(|e| single(format!("define_data: {e}")))?;
        let len = text.len();
        data.insert(text, (id, len));
    }
    Ok(data)
}

/// Every string, keyword and symbol text the program's code materializes, in
/// traversal order and with duplicates: the literals of each method body and of
/// the main body, the missing-implementation message of each protocol
/// dispatch stub (#1057), and the arity-error name of each other function
/// (#1064).
pub(crate) fn program_strings(program: &Program) -> Vec<String> {
    let mut strings = Vec::new();
    for function in &program.functions {
        match &function.dispatch {
            Dispatch::Protocol { missing, .. } => strings.push(missing.clone()),
            Dispatch::None => strings.push(crate::arity_error::jvm_fn_name(&function.name)),
            Dispatch::Multi(_) => {}
        }
        for method in &function.methods {
            collect_strings(&method.body, &mut strings);
        }
    }
    for ast in &program.main_body {
        collect_strings(ast, &mut strings);
    }
    strings
}

/// Appends every string, keyword and symbol literal reachable from `ast` to `out`,
/// in traversal order and with duplicates.
///
/// The caller deduplicates the list and emits each text once as object data, so
/// generated code can build these values from static UTF-8 bytes.
pub(crate) fn collect_strings(ast: &Ast, out: &mut Vec<String>) {
    match ast {
        Ast::Str(s) => out.push(s.clone()),
        Ast::Keyword(s) | Ast::Symbol(s) => out.push(s.clone()),
        Ast::VecLit(items) | Ast::SetLit(items) => {
            items.iter().for_each(|a| collect_strings(a, out))
        }
        Ast::MapLit(pairs) => pairs.iter().for_each(|(k, v)| {
            collect_strings(k, out);
            collect_strings(v, out);
        }),
        Ast::If(a, c, d) => {
            collect_strings(a, out);
            collect_strings(c, out);
            collect_strings(d, out);
        }
        Ast::Do(v) => v.iter().for_each(|a| collect_strings(a, out)),
        Ast::Recur(v) => v.iter().for_each(|a| collect_strings(a, out)),
        Ast::MakeFn { captures, .. } => captures.iter().for_each(|a| collect_strings(a, out)),
        Ast::CallValue { f, args, .. } => {
            collect_strings(f, out);
            args.iter().for_each(|a| collect_strings(a, out));
        }
        Ast::Apply { f, fixed, coll, .. } => {
            collect_strings(f, out);
            fixed.iter().for_each(|a| collect_strings(a, out));
            collect_strings(coll, out);
        }
        Ast::MakeRecord { type_name, fields } => {
            out.push(type_name.clone());
            fields.iter().for_each(|(fname, v)| {
                out.push(fname.clone());
                collect_strings(v, out);
            });
        }
        Ast::RegisterMethod { key, impl_fn, .. } => {
            collect_strings(key, out);
            collect_strings(impl_fn, out);
        }
        Ast::Loop { slots, body } | Ast::Let { slots, body } => {
            slots.iter().for_each(|(_, a)| collect_strings(a, out));
            collect_strings(body, out);
        }
        Ast::Call { args, .. } => args.iter().for_each(|a| collect_strings(a, out)),
        Ast::DefGlobal { value, .. } => collect_strings(value, out),
        Ast::RegisterMulti { dispatch_fn, .. } => collect_strings(dispatch_fn, out),
        _ => {}
    }
}

#[cfg(test)]
#[path = "../tests/unit/constants/mod.rs"]
mod tests;
