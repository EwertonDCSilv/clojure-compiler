//! Case shards: one slice of the suite, for running it in parallel processes.
//!
//! `scripts/conformance.sh` starts one `clojure-conformance` process per
//! shard (`--shard K/N`), each with its own report directory, and adds their
//! summaries. A case belongs to shard `fnv1a(id) % N`, a function of the case
//! identifier alone. A shard is therefore the same whatever other cases
//! exist, so a baseline row of a deleted case still falls in exactly one
//! shard, which reports it as removed.

/// Shard `index` of `count`, as `--shard index/count` names it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shard {
    /// Zero-based shard number, below `count`.
    pub index: u32,
    /// Number of shards, at least 1.
    pub count: u32,
}

impl Shard {
    /// Parses `K/N`, with `N` at least 1 and `K` below `N`.
    ///
    /// # Errors
    ///
    /// Returns a message naming the malformed value.
    pub fn parse(value: &str) -> Result<Self, String> {
        let invalid = || format!("invalid --shard value `{value}`; expected K/N with 0 <= K < N");
        let (index, count) = value.split_once('/').ok_or_else(invalid)?;
        let index: u32 = index.parse().map_err(|_| invalid())?;
        let count: u32 = count.parse().map_err(|_| invalid())?;
        if count == 0 || index >= count {
            return Err(invalid());
        }
        Ok(Self { index, count })
    }

    /// Whether the case or baseline row identified by `id` is in this shard.
    pub fn contains(&self, id: &str) -> bool {
        fnv1a(id) % u64::from(self.count) == u64::from(self.index)
    }
}

/// The 64-bit FNV-1a hash of `text`: stable across runs, platforms and
/// toolchains, unlike `std`'s randomly seeded hasher.
fn fnv1a(text: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    text.bytes().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
#[path = "../tests/unit/shard/mod.rs"]
mod tests;
