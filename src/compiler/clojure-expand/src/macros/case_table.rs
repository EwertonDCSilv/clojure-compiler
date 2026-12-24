//! The dispatch table of the JVM `case` macro (#1232).
//!
//! Clojure 1.12.5 expands `(case e test then ... default?)` to
//! `(let [G e] (case* G shift mask default imap switch-type test-type
//! skip-check?))`. [`build`] computes the same operands from the test
//! constants: integers in the `int` range, BigInts included, dispatch on
//! their value (`:int`) and print as `int` constants,
//! keywords on their hash (`:hash-identity`), and any other mix on
//! `clojure.lang.Util/hash` (`:hash-equiv`), through
//! [`jvm_hash::hash_code`](super::jvm_hash::hash_code). A table whose keys
//! span fewer than 8192 values is `:compact` with no shift or mask; otherwise
//! the smallest `mask` (1 to 13 bits) and `shift` (0 to 30) that keep the keys
//! distinct make it `:compact`, and without one it is `:sparse`. Hash
//! collisions merge into one entry per hash, whose result is a
//! `(condp = G 'test then ... default)` over the colliding constants, and
//! whose key is listed in `skip-check`.
//!
//! `imap` is sorted by key, as the JVM's `sorted-map`. Constants are taken in
//! source order, the order of the JVM's array map up to eight tests; past
//! eight, the order of colliding constants inside one `condp` and of the
//! `skip-check` set may differ from the JVM's hash-map order, with the same
//! dispatch.

use super::exact_number::Exact;
use super::jvm_hash::hash_code;
use clojure_syntax::{Form, SForm};

/// The largest key span of a table without shift and mask, the JVM's
/// `max-switch-table-size`.
const MAX_TABLE_SPAN: i64 = 1 << MAX_MASK_BITS;

/// The widest mask the JVM tries, `max-mask-bits`.
const MAX_MASK_BITS: u32 = 13;

/// How `case*` compares the tested value with a table entry's constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestType {
    /// Every constant is an integer in the `int` range.
    Int,
    /// Every constant is a keyword.
    HashIdentity,
    /// Any other mix of constants.
    HashEquiv,
}

impl TestType {
    /// The keyword name the JVM prints, without the colon.
    pub fn name(self) -> &'static str {
        match self {
            TestType::Int => "int",
            TestType::HashIdentity => "hash-identity",
            TestType::HashEquiv => "hash-equiv",
        }
    }
}

/// One table entry: its key, the constant `case*` compares, and the result.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The shifted and masked value or hash.
    pub key: i64,
    /// The constant, or the collision hash of a merged entry.
    pub test: SForm,
    /// The result form.
    pub then: SForm,
}

/// Where a table's keys come from: the right shift and mask applied to a
/// value or hash, and whether the result indexes a dense table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Right shift applied to a value or hash before masking.
    pub shift: i64,
    /// Mask applied after the shift; 0 for none.
    pub mask: i64,
    /// Whether the keys index a dense table (`compact`) or not (`sparse`).
    pub compact: bool,
}

/// The operands of `case*` after the local and the default.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// The shift, mask and compactness of the keys.
    pub layout: Layout,
    /// Entries sorted by key.
    pub entries: Vec<Entry>,
    /// How constants are compared.
    pub test_type: TestType,
    /// The keys of merged collision entries, for the hash test types.
    pub skip_check: Vec<i64>,
}

/// A test constant with its result.
type Clause = (SForm, SForm);

/// The table of `clauses`, already split from list tests, or `None` when it
/// has no clause, repeats a constant, or holds a constant whose JVM hash is
/// not reproduced. `collision` builds the merged result of colliding
/// clauses.
pub fn build(clauses: Vec<Clause>, collision: &mut dyn FnMut(&[Clause]) -> SForm) -> Option<Table> {
    if clauses.is_empty() || duplicate(&clauses).is_some() {
        return None;
    }
    let ints: Option<Vec<i64>> = clauses.iter().map(|(test, _)| int_constant(test)).collect();
    if let Some(values) = ints {
        return Some(int_table(&clauses, &values));
    }
    let keywords = clauses
        .iter()
        .all(|(test, _)| matches!(test.node.strip_meta(), Form::Keyword(_)));
    let test_type = if keywords {
        TestType::HashIdentity
    } else {
        TestType::HashEquiv
    };
    hash_table(clauses, test_type, collision)
}

/// The first constant that an earlier clause already tests, which the JVM
/// rejects as a duplicate case test constant, or `None`. Constants compare by
/// [`equality_key`], so a vector or list constant matches whatever its source
/// position, `1` matches `1N` and `1.0M` matches `1.00M`, as `=` decides.
pub fn duplicate(clauses: &[Clause]) -> Option<&SForm> {
    let keys: Vec<String> = clauses.iter().map(|(test, _)| equality_key(test)).collect();
    (1..clauses.len())
        .find(|&i| keys[..i].contains(&keys[i]))
        .map(|i| &clauses[i].0)
}

/// A text equal for two `=` constants: integers and BigInts by value,
/// BigDecimals by value whatever their scale, any other constant by its
/// printed form.
fn equality_key(test: &SForm) -> String {
    match (test.node.strip_meta(), Exact::of(&test.node)) {
        (Form::Int(value), _) => format!("integer {value}"),
        (_, Some(exact)) => exact.equality_key(),
        (form, None) => form.to_string(),
    }
}

/// The value of an integer constant in the `int` range, a BigInt included.
fn int_constant(test: &SForm) -> Option<i64> {
    let value = match (test.node.strip_meta(), Exact::of(&test.node)) {
        (Form::Int(value), _) => *value,
        (_, Some(Exact::Integer { value, .. })) => i64::try_from(value).ok()?,
        _ => return None,
    };
    i32::try_from(value).is_ok().then_some(value)
}

/// The `:int` table of `clauses`, whose constants have `values`. Each
/// constant prints as the integer `(int test)` gives, so `1N` prints as `1`.
fn int_table(clauses: &[Clause], values: &[i64]) -> Table {
    let ints: Vec<Clause> = clauses
        .iter()
        .zip(values)
        .map(|((test, then), value)| (int_form(*value, test), then.clone()))
        .collect();
    let layout = layout(values);
    let entries = entries(&ints, values, layout);
    finish(layout, entries, TestType::Int, Vec::new())
}

/// The hash table of `clauses`, merging collisions as the JVM's
/// `merge-hash-collisions` does and laying the merged clauses out again.
fn hash_table(
    clauses: Vec<Clause>,
    test_type: TestType,
    collision: &mut dyn FnMut(&[Clause]) -> SForm,
) -> Option<Table> {
    let hashes: Vec<i64> = clauses
        .iter()
        .map(|(test, _)| hash_code(&test.node).map(i64::from))
        .collect::<Option<_>>()?;
    let buckets = buckets(&clauses, &hashes);
    if buckets.iter().all(|(_, bucket)| bucket.len() == 1) {
        let layout = layout(&hashes);
        let entries = entries(&clauses, &hashes, layout);
        return Some(finish(layout, entries, test_type, Vec::new()));
    }
    let mut merged = Vec::new();
    let mut merged_hashes = Vec::new();
    let mut skip = Vec::new();
    for (hash, bucket) in &buckets {
        merged_hashes.push(*hash);
        if let [single] = bucket.as_slice() {
            merged.push(single.clone());
        } else {
            merged.push((int_form(*hash, &bucket[0].0), collision(bucket)));
            skip.push(*hash);
        }
    }
    let layout = layout(&merged_hashes);
    if layout.mask != 0 {
        skip = skip.into_iter().map(|h| shift_mask(layout, h)).collect();
    }
    let entries = entries(&merged, &merged_hashes, layout);
    Some(finish(layout, entries, test_type, skip))
}

/// The clauses grouped by hash, each group in source order and the groups in
/// the order of their first clause.
fn buckets(clauses: &[Clause], hashes: &[i64]) -> Vec<(i64, Vec<Clause>)> {
    let mut groups: Vec<(i64, Vec<Clause>)> = Vec::new();
    for (clause, hash) in clauses.iter().zip(hashes) {
        match groups.iter_mut().find(|(h, _)| h == hash) {
            Some((_, group)) => group.push(clause.clone()),
            None => groups.push((*hash, vec![clause.clone()])),
        }
    }
    groups
}

/// The entries of `clauses` keyed by their values or `hashes`, shifted and
/// masked as `layout` says.
fn entries(clauses: &[Clause], hashes: &[i64], layout: Layout) -> Vec<Entry> {
    clauses
        .iter()
        .zip(hashes)
        .map(|((test, then), hash)| Entry {
            key: shift_mask(layout, *hash),
            test: test.clone(),
            then: then.clone(),
        })
        .collect()
}

/// The integer literal `value` at the span of `at`.
fn int_form(value: i64, at: &SForm) -> SForm {
    clojure_span::Spanned::new(Form::Int(value), at.span)
}

/// The shift, mask and compactness of a table over `keys`, as the JVM's
/// `prep-ints` and `prep-hashes` choose them for distinct keys.
fn layout(keys: &[i64]) -> Layout {
    if fits_table(keys) {
        return Layout {
            shift: 0,
            mask: 0,
            compact: true,
        };
    }
    match min_hash(keys) {
        Some((shift, mask)) => Layout {
            shift,
            mask,
            compact: true,
        },
        None => Layout {
            shift: 0,
            mask: 0,
            compact: false,
        },
    }
}

/// Whether `keys` span fewer values than [`MAX_TABLE_SPAN`].
fn fits_table(keys: &[i64]) -> bool {
    let max = keys.iter().max().copied().unwrap_or(0);
    let min = keys.iter().min().copied().unwrap_or(0);
    max - min < MAX_TABLE_SPAN
}

/// The JVM's `maybe-min-hash`: the first `(shift, mask)`, masks from 1 to
/// [`MAX_MASK_BITS`] bits and, for each, shifts from 0 to 30, under which
/// `keys` stay distinct.
fn min_hash(keys: &[i64]) -> Option<(i64, i64)> {
    (1..=MAX_MASK_BITS)
        .map(|bits| (1i64 << bits) - 1)
        .flat_map(|mask| (0..31).map(move |shift| (shift, mask)))
        .find(|&(shift, mask)| {
            distinct_under(
                keys,
                Layout {
                    shift,
                    mask,
                    compact: true,
                },
            )
        })
}

/// Whether `keys` stay distinct after [`shift_mask`].
fn distinct_under(keys: &[i64], layout: Layout) -> bool {
    let mut seen: Vec<i64> = keys.iter().map(|&k| shift_mask(layout, k)).collect();
    seen.sort_unstable();
    seen.windows(2).all(|pair| pair[0] != pair[1])
}

/// `(bit-and (bit-shift-right key shift) mask)`, or `key` without a mask.
fn shift_mask(layout: Layout, key: i64) -> i64 {
    if layout.mask == 0 {
        key
    } else {
        (key >> layout.shift) & layout.mask
    }
}

/// The table with its entries sorted by key.
fn finish(
    layout: Layout,
    mut entries: Vec<Entry>,
    test_type: TestType,
    mut skip_check: Vec<i64>,
) -> Table {
    entries.sort_by_key(|entry| entry.key);
    skip_check.sort_unstable();
    Table {
        layout,
        entries,
        test_type,
        skip_check,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/case_table/mod.rs"]
mod tests;
