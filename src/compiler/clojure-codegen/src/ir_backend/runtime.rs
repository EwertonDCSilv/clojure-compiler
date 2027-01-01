//! Emission of the IR backend's runtime calls, heap constants, and globals
//! (#1445).
//!
//! A `RuntimeCall` calls the runtime import of its symbol, which
//! `declare_runtime` declared from `runtime/abi.tsv`, so the call has the
//! ABI's signature; the subset check has already verified the symbol and the
//! argument count against the same table. A `LoadConstant` rebuilds the pool
//! entry as its analyzer literal and emits it with the direct path's literal
//! code, so a constant has the same cache, construction, and duplicate-key
//! check as on the direct path. A global is a raw-index slot of
//! `cljn_globals`, read with `cljn_global_get` and set with
//! `cljn_global_set`, as on the direct path.
//!
//! GC: a runtime call that may allocate is a safepoint, so the root plan
//! keeps each of its heap operands in a frame slot across it. The literal
//! code pushes a temporary root of the value it builds; the backend pops it
//! at once, since the plan roots the value when a later safepoint needs it.
//! A defined global is a permanent root.
//!
//! ABI: an operand of an unboxed fixnum representation is passed as the
//! machine word the runtime parameter expects, such as a count or a flag
//! word; every other operand is the tagged value.

use super::scalar;
use crate::inline_double::Division;
use crate::CValue;
use crate::FnGen;
use clojure_analyzer::Ast;
use clojure_ir::{ConstId, Constant, HeapConstant, PoolItem};
use cranelift_codegen::ir::{types, InstBuilder};
use cranelift_module::{FuncOrDataId, Module as _};

/// Calls the runtime function `symbol` with the machine words `arguments`;
/// its result, or `None` for a `void` function.
///
/// # Errors
///
/// When the object declares no runtime function `symbol` or its signature
/// has a parameter or result that is not a 64-bit word, which no lowering
/// emits.
pub(super) fn call(
    generator: &mut FnGen<'_>,
    symbol: &str,
    arguments: &[CValue],
) -> Result<Option<CValue>, String> {
    let Some(FuncOrDataId::Func(id)) = generator.module.get_name(symbol) else {
        return Err(format!("{symbol} não é uma função importada do runtime"));
    };
    let signature = &generator
        .module
        .declarations()
        .get_function_decl(id)
        .signature;
    let words = signature
        .params
        .iter()
        .chain(&signature.returns)
        .all(|param| param.value_type == types::I64);
    if !words || signature.params.len() != arguments.len() {
        return Err(format!("{symbol} não tem assinatura de palavras da ABI"));
    }
    generator.stats.borrow_mut().runtime_abi_calls += 1;
    generator.flush_sp();
    let function = generator.func_ref(id);
    let call = generator.builder.ins().call(function, arguments);
    generator.sync_sp();
    Ok(generator.builder.inst_results(call).first().copied())
}

/// What [`inline_call`] knows of the words of a runtime call.
#[derive(Clone, Copy)]
pub(super) struct Inline {
    /// Whether every word is a tagged value.
    pub(super) tagged: bool,
    /// Whether an operand may be a boxed number of the backend's boxed doubles.
    pub(super) may_be_double: bool,
}

/// The value of the runtime call of `symbol` on `words` emitted with an
/// inline fast path, the call being its slow path; `None` for a call without
/// one, which [`call`] emits.
///
/// - `cljn_cons` of tagged values allocates inline (#1172);
/// - `/` of tagged values divides doubles inline when an operand may be a
///   boxed double (#1181), and follows IEEE 754 with a statically double
///   operand (#1473);
/// - `nil?` compares the one immediate word of nil (#1471);
/// - `(:k x)` with a literal keyword reads a declared field of a record or
///   an entry of an array map at the index its site remembers (#1168).
///
/// GC: each slow path stores the pending slow-path roots before its call, as
/// [`call`] does; the fast paths of `/`, `nil?` and the field read never
/// allocate, and the inline cons allocates as `cljn_cons`.
pub(super) fn inline_call(
    generator: &mut FnGen<'_>,
    symbol: &str,
    words: &[CValue],
    inline: Inline,
) -> Option<CValue> {
    Some(match (symbol, words, inline.tagged) {
        ("cljn_cons", [head, tail], true) => generator.cons_values(*head, *tail),
        ("cljn_div", [dividend, divisor], true) => {
            let division = if inline.may_be_double {
                Division::MayBeDouble
            } else {
                Division::Generic
            };
            generator.div_values((*dividend, *divisor), division)
        }
        (clojure_ir::DIVIDE_DOUBLE, [dividend, divisor], true) => {
            generator.div_values((*dividend, *divisor), Division::StaticDouble)
        }
        ("cljn_nilp", [value], tagged) => scalar::is_nil(generator, *value, tagged),
        ("cljn_get_keyword", [coll, key], true) => generator.keyword_get_values(*coll, *key),
        _ => return None,
    })
}

/// The heap constant `id` of `pool`, built by the direct path's literal code.
///
/// # Errors
///
/// When the pool has no entry `id`, or the literal code rejects the rebuilt
/// literal.
pub(super) fn constant(
    generator: &mut FnGen<'_>,
    pool: &[HeapConstant],
    id: ConstId,
) -> Result<CValue, String> {
    let literal = pooled(pool, id)?;
    let (value, pushed) = generator
        .operand(&literal)
        .map_err(|diagnostic| diagnostic.message)?;
    if pushed {
        generator.gc_popn(1);
    }
    Ok(value)
}

/// Reads global `index`.
pub(super) fn global_read(generator: &mut FnGen<'_>, index: u32) -> CValue {
    let index = generator.builder.ins().iconst(types::I64, i64::from(index));
    generator.call1(generator.rt.global_get, index)
}

/// Sets global `index` to the tagged `value`.
pub(super) fn global_define(generator: &mut FnGen<'_>, index: u32, value: CValue) {
    let index = generator.builder.ins().iconst(types::I64, i64::from(index));
    generator.call2(generator.rt.global_set, index, value);
}

/// The analyzer literal of pool entry `id`.
fn pooled(pool: &[HeapConstant], id: ConstId) -> Result<Ast, String> {
    let constant = pool
        .get(id.0 as usize)
        .ok_or_else(|| format!("constante c{} fora do pool", id.0))?;
    let items = |items: &[PoolItem]| -> Result<Vec<Ast>, String> {
        items.iter().map(|item| literal(pool, item)).collect()
    };
    Ok(match constant {
        HeapConstant::Float(bits) => Ast::Float(f64::from_bits(*bits)),
        HeapConstant::Str(text) => Ast::Str(text.clone()),
        HeapConstant::Keyword(name) => Ast::Keyword(name.clone()),
        HeapConstant::Symbol(name) => Ast::Symbol(name.clone()),
        HeapConstant::Vector(elements) => Ast::VecLit(items(elements)?),
        HeapConstant::Set(elements) => Ast::SetLit(items(elements)?),
        HeapConstant::Map(entries) => Ast::MapLit(
            entries
                .iter()
                .map(|(key, value)| Ok((literal(pool, key)?, literal(pool, value)?)))
                .collect::<Result<_, String>>()?,
        ),
    })
}

/// The analyzer literal of the collection element `item`.
fn literal(pool: &[HeapConstant], item: &PoolItem) -> Result<Ast, String> {
    match item {
        PoolItem::Immediate(Constant::Fixnum(value)) => Ok(Ast::Int(*value)),
        PoolItem::Immediate(Constant::Boolean(value)) => Ok(Ast::Bool(*value)),
        PoolItem::Immediate(Constant::Nil) => Ok(Ast::Nil),
        PoolItem::Immediate(Constant::Double(bits)) => Ok(Ast::Float(f64::from_bits(*bits))),
        PoolItem::Pooled(id) => pooled(pool, *id),
    }
}

/// The texts of `pool` that its literals build from static bytes: every
/// string, keyword, and symbol.
pub(super) fn texts(pool: &[HeapConstant]) -> impl Iterator<Item = String> + '_ {
    pool.iter().filter_map(|constant| match constant {
        HeapConstant::Str(text) | HeapConstant::Keyword(text) | HeapConstant::Symbol(text) => {
            Some(text.clone())
        }
        _ => None,
    })
}
