//! `clojure.lang.Util/hasheq` over bootstrap values (#1201, #1279).
//!
//! - Longs and BigInts in the long range hash with `Murmur3.hashLong`; a
//!   wider BigInt with `BigInteger.hashCode`.
//! - Doubles hash with `Double.hashCode`, except `-0.0`, which hashes as `0`.
//! - Strings hash with `Murmur3.hashInt` of `String.hashCode`; symbols
//!   combine the Murmur3 hash of their name with their namespace's
//!   `String.hashCode`; keywords add the golden-ratio constant to it.
//! - Lists, vectors and seqs hash with `Murmur3.hashOrdered`; maps and sets
//!   with `Murmur3.hashUnordered`, a map entry being the vector `[k v]`.
//! - Values equal only to themselves (functions, atoms, Vars, host objects)
//!   hash their allocation address, as `System.identityHashCode` varies.
//!
//! The persistent maps and sets of this crate ([`crate::PMap`],
//! [`crate::PSet`]) key their tries by [`hasheq`], so they iterate in the
//! JVM's (and the C runtime's) hash order; [`in_hash_order`] gives that order
//! for a list of items.

use crate::{realized_items, Value};
use clojure_syntax::Name;
use std::rc::Rc;

/// `Murmur3`'s first mixing constant.
const C1: u32 = 0xcc9e_2d51;
/// `Murmur3`'s second mixing constant.
const C2: u32 = 0x1b87_3593;
/// `Util.hashCombine`'s and `Keyword.hasheq`'s golden-ratio constant.
const GOLDEN: u32 = 0x9e37_79b9;
/// The `Double.hashCode` input of every NaN, `doubleToLongBits`'s canonical NaN.
const CANONICAL_NAN_BITS: u64 = 0x7ff8_0000_0000_0000;

/// The number of hash bits each trie level of `PersistentHashMap` consumes.
const TRIE_BITS: u32 = 5;
/// The trie levels a 32-bit hash spans: six of five bits and one of two.
const TRIE_LEVELS: u32 = 7;

/// `items`, distinct, in the order a `PersistentHashSet` holding them iterates:
/// `nil` first, then the trie order, which compares the hashes five bits at a
/// time from the low bits; items of equal hash keep their order, as in a
/// `HashCollisionNode`. O(n log n) hashes.
pub fn in_hash_order(mut items: Vec<Value>) -> Vec<Value> {
    items.sort_by_cached_key(trie_position);
    items
}

/// The rank of `v` in a hash trie's iteration: `nil` before every hash, and
/// the hash's five-bit groups, the lowest first, as the most significant.
pub(crate) fn trie_position(v: &Value) -> i64 {
    if matches!(v.unmeta(), Value::Nil) {
        return -1;
    }
    let hash = hasheq(v) as u32;
    (0..TRIE_LEVELS).fold(0i64, |rank, level| {
        let group = (hash >> (TRIE_BITS * level)) & ((1 << TRIE_BITS) - 1);
        (rank << TRIE_BITS) | i64::from(group)
    })
}

/// `Util.hasheq` of `v`: the hash `clojure.core/hash` returns, and the
/// key of the persistent maps and sets. A reified value with a hash identity
/// hashes as its method did (#1367).
pub fn hasheq(v: &Value) -> i32 {
    match v.unmeta() {
        Value::Nil => 0,
        Value::Bool(b) => boolean_hash(*b),
        Value::Int(n) => hash_long(*n),
        Value::BigInt(n) => big_int_hash(*n),
        Value::Float(f) => double_hash(*f),
        Value::Char(c) => *c as i32,
        Value::Str(s) => hash_int(string_hash_code(s)),
        Value::Symbol(name) => symbol_hasheq(name),
        Value::Keyword(name) => (symbol_hasheq(name) as u32).wrapping_add(GOLDEN) as i32,
        Value::Vector(items) => hash_ordered(items.iter()),
        Value::Map(pairs) => match crate::reify_identity::identity_of(pairs) {
            Some(identity) => crate::reify_identity::identity_hash(&identity),
            None => hash_unordered(pairs.iter().map(|(k, v)| entry_hash(k, v))),
        },
        Value::Set(items) => hash_unordered(items.iter().map(hasheq)),
        other @ Value::Host(object) => {
            crate::host::host_hash(object).unwrap_or_else(|| identity_hash(other))
        }
        other => sequential_hash(other).unwrap_or_else(|| identity_hash(other)),
    }
}

/// `Boolean.hashCode`.
fn boolean_hash(b: bool) -> i32 {
    if b {
        1231
    } else {
        1237
    }
}

/// `Murmur3.hashOrdered` of a list or a realized seq, or `None` for a value
/// that is not sequential.
fn sequential_hash(v: &Value) -> Option<i32> {
    Some(hash_ordered(realized_items(v)?.iter()))
}

/// The hash of a value equal only to itself: its allocation address, as
/// `System.identityHashCode` gives a JVM object a hash of its own.
pub fn identity_hash(v: &Value) -> i32 {
    let address = match v {
        Value::Regex(r) => std::sync::Arc::as_ptr(r).cast::<u8>() as usize,
        Value::Fn(f) => Rc::as_ptr(f).cast::<u8>() as usize,
        Value::Native(f) => Rc::as_ptr(f) as usize,
        Value::Atom(a) => Rc::as_ptr(a) as usize,
        Value::Exception(e) => Rc::as_ptr(e) as usize,
        Value::Var(var) => Rc::as_ptr(var) as usize,
        Value::Namespace(ns) => Rc::as_ptr(ns) as usize,
        Value::Writer(w) => Rc::as_ptr(w) as usize,
        Value::Delay(d) => Rc::as_ptr(d) as usize,
        Value::Host(h) => Rc::as_ptr(h) as usize,
        _ => 0,
    };
    (address as u64 ^ (address as u64 >> 32)) as i32
}

/// `MapEntry.hasheq`: the ordered hash of the vector `[k v]`.
fn entry_hash(k: &Value, v: &Value) -> i32 {
    hash_ordered([k, v].into_iter())
}

/// `Double.hashCode`, with `-0.0` hashing as `0.0`, as `Numbers.hasheq`.
fn double_hash(f: f64) -> i32 {
    if f == 0.0 {
        return 0;
    }
    let bits = if f.is_nan() {
        CANONICAL_NAN_BITS
    } else {
        f.to_bits()
    };
    (bits ^ (bits >> 32)) as i32
}

/// `BigInt.hasheq`: `Murmur3.hashLong` in the long range, else the
/// `BigInteger.hashCode` of the big-endian 32-bit magnitude words.
fn big_int_hash(n: i128) -> i32 {
    if let Ok(long) = i64::try_from(n) {
        return hash_long(long);
    }
    let magnitude = n.unsigned_abs();
    let words = (0..4).rev().map(|i| (magnitude >> (32 * i)) as u32);
    let h = words.fold(0u32, |h, word| h.wrapping_mul(31).wrapping_add(word));
    if n < 0 {
        h.wrapping_neg() as i32
    } else {
        h as i32
    }
}

/// `Symbol.hasheq`: `hashCombine` of the name's Murmur3 hash and the
/// namespace's `String.hashCode`, 0 without a namespace.
fn symbol_hasheq(name: &Name) -> i32 {
    let ns = name.ns.as_deref().map_or(0, string_hash_code);
    hash_combine(hash_unencoded_chars(&name.name), ns)
}

/// `String.hashCode` over the UTF-16 code units of `s`.
fn string_hash_code(s: &str) -> i32 {
    s.encode_utf16().fold(0u32, |h, unit| {
        h.wrapping_mul(31).wrapping_add(u32::from(unit))
    }) as i32
}

/// `Util.hashCombine`: `seed ^ (hash + 0x9e3779b9 + (seed << 6) + (seed >> 2))`.
fn hash_combine(seed: i32, hash: i32) -> i32 {
    let mixed = (hash as u32)
        .wrapping_add(GOLDEN)
        .wrapping_add((seed as u32) << 6)
        .wrapping_add((seed >> 2) as u32);
    seed ^ mixed as i32
}

/// `Murmur3.hashOrdered`: `31 * h + hasheq(x)` from 1, mixed with the count.
fn hash_ordered<'a>(items: impl Iterator<Item = &'a Value>) -> i32 {
    let (hash, count) = items.fold((1u32, 0u32), |(h, n), item| {
        (h.wrapping_mul(31).wrapping_add(hasheq(item) as u32), n + 1)
    });
    mix_coll_hash(hash, count)
}

/// `Murmur3.hashUnordered`: the sum of the item hashes, mixed with the count.
fn hash_unordered(hashes: impl Iterator<Item = i32>) -> i32 {
    let (hash, count) = hashes.fold((0u32, 0u32), |(h, n), item| {
        (h.wrapping_add(item as u32), n + 1)
    });
    mix_coll_hash(hash, count)
}

/// `Murmur3.mixCollHash`: the hash of a collection whose ordered or
/// unordered item hash is `hash` and whose count is `count`.
pub fn mix_coll_hash(hash: u32, count: u32) -> i32 {
    fmix(mix_h1(0, mix_k1(hash)), count) as i32
}

/// `Murmur3.hashInt`; 0 hashes to 0.
fn hash_int(input: i32) -> i32 {
    if input == 0 {
        return 0;
    }
    fmix(mix_h1(0, mix_k1(input as u32)), 4) as i32
}

/// `Murmur3.hashLong`: the low then the high word; 0 hashes to 0.
fn hash_long(input: i64) -> i32 {
    if input == 0 {
        return 0;
    }
    let bits = input as u64;
    let h1 = mix_h1(0, mix_k1(bits as u32));
    fmix(mix_h1(h1, mix_k1((bits >> 32) as u32)), 8) as i32
}

/// `Murmur3.hashUnencodedChars` over the UTF-16 code units of `s`, two
/// units per block.
fn hash_unencoded_chars(s: &str) -> i32 {
    let units: Vec<u32> = s.encode_utf16().map(u32::from).collect();
    let mut blocks = units.chunks_exact(2);
    let mut h1 = blocks
        .by_ref()
        .fold(0, |h1, pair| mix_h1(h1, mix_k1(pair[0] | (pair[1] << 16))));
    if let [last] = blocks.remainder() {
        h1 ^= mix_k1(*last);
    }
    fmix(h1, 2 * units.len() as u32) as i32
}

/// `Murmur3.mixK1`.
fn mix_k1(k1: u32) -> u32 {
    k1.wrapping_mul(C1).rotate_left(15).wrapping_mul(C2)
}

/// `Murmur3.mixH1`.
fn mix_h1(h1: u32, k1: u32) -> u32 {
    (h1 ^ k1)
        .rotate_left(13)
        .wrapping_mul(5)
        .wrapping_add(0xe654_6b64)
}

/// `Murmur3.fmix`, the final avalanche over `length` bytes.
fn fmix(h1: u32, length: u32) -> u32 {
    let mut h = h1 ^ length;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}
