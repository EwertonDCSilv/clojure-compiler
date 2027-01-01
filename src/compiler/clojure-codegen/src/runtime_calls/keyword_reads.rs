//! Inline read of `(:k m)` and `(get m :k)` with a literal keyword on a
//! record or an array map (#1168), shared by the direct path and the IR
//! backend.
//!
//! Each site owns an anonymous, zero-initialized, writable 8-byte cell with
//! the index of the entry it last read. A record whose declared keys all sit
//! in the tail node of their vector, and an array map, are read at that index
//! once the key there is the site's keyword; otherwise the site scans the
//! keys, remembers the index it finds and reads the value. An array map
//! without the key gives nil, as `cljn_get_keyword` does. Every other
//! receiver, a record whose keys fill a trie (more than 32 fields), and a key
//! that is no declared field of a record, such as an extension entry, call
//! `cljn_get_keyword`, which owns their complete semantics.
//!
//! The index is a guess that the fast path checks against the receiver's own
//! keys before the read, so a stale index, a receiver of another layout at
//! the same site, or a cell written by a concurrent thread never reads a wrong
//! entry: no invalidation is needed.
//!
//! INVARIANT: the type byte is read only after the pointer guard, the count
//! and keys only once the type is known, the keys vector of a record only
//! when its count is positive, and a key or value only at an index below the
//! count. The keywords are interned (ADR-0036), so comparing words compares
//! keys, as `keyword_map_get` and `record_field_index` do.
//!
//! GC: the fast path and the scan neither allocate nor move anything, and
//! the cell holds a raw index, which no collector scans. The caller keeps
//! both operands rooted across the slow-path call, as for the plain call.
//!
//! ABI: the `Record`, `Map`, `PVec` and `VNode` offsets of
//! [`crate::constants`] follow runtime/00_types.c.

use crate::constants::{
    MAP_KV, MAP_N, NIL, PV_TAIL, PV_TAILLEN, REC_KEYS, REC_N, REC_VALS, T_MAP, T_RECORD,
    VNODE_SLOTS,
};
use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, Block, InstBuilder};
use cranelift_module::{DataDescription, DataId, Module as _};

/// Where a layout keeps the value of entry `i`.
#[derive(Clone, Copy)]
enum ValueAt {
    /// At this byte offset from the address of the key of entry `i`.
    AfterKey(i32),
    /// At `base + (i << shift)`, apart from the keys.
    Base(CValue),
}

/// Where one receiver layout keeps its keys and values, and where a read
/// goes.
#[derive(Clone, Copy)]
struct Entries {
    /// The number of entries.
    count: CValue,
    /// The address the key of entry `i` is read at, `keys + (i << shift)`.
    keys: CValue,
    /// Where the value of entry `i` is read.
    values: ValueAt,
    /// The log2 of the distance between two entries, in bytes.
    shift: i64,
    /// The block a missing key goes to.
    missing: Block,
}

/// The values every layout of one site shares.
#[derive(Clone, Copy)]
struct Site {
    /// The site's keyword.
    key: CValue,
    /// The address of the site's index cell.
    cell: CValue,
    /// The merge block, whose parameter is the result.
    merge: Block,
    /// The call of `cljn_get_keyword`.
    slow: Block,
}

impl FnGen<'_> {
    /// `(:k coll)` of the evaluated `coll` and interned keyword `key`: the
    /// declared field of a record or the entry of an array map read inline,
    /// else `cljn_get_keyword`.
    ///
    /// GC: the caller keeps both values rooted across the slow path.
    pub(crate) fn keyword_get_values(&mut self, coll: CValue, key: CValue) -> CValue {
        let Some(cell) = self.field_index_cell() else {
            return self.call2(self.rt.p_get_keyword, coll, key);
        };
        self.stats.borrow_mut().inline_keyword_reads += 1;
        let site = Site {
            key,
            cell,
            merge: self.builder.create_block(),
            slow: self.builder.create_block(),
        };
        self.builder.append_block_param(site.merge, types::I64);
        let record_b = self.builder.create_block();
        let map_b = self.builder.create_block();
        self.dispatch_layout(coll, (record_b, map_b), site.slow);
        self.record_read(record_b, coll, site);
        self.map_read(map_b, coll, site);

        self.builder.switch_to_block(site.slow);
        self.builder.seal_block(site.slow);
        let result = self.call2(self.rt.p_get_keyword, coll, key);
        self.builder.ins().jump(site.merge, &[result.into()]);

        self.builder.switch_to_block(site.merge);
        self.builder.seal_block(site.merge);
        self.builder.block_params(site.merge)[0]
    }

    /// Branches on the layout of `coll`: to `record_b` for a record, to
    /// `map_b` for an array map, and to `slow` for anything else.
    fn dispatch_layout(&mut self, coll: CValue, (record_b, map_b): (Block, Block), slow: Block) {
        let type_b = self.builder.create_block();
        let other_b = self.builder.create_block();
        let nonzero_b = self.builder.create_block();
        let low3 = self.builder.ins().band_imm_s(coll, 7);
        self.builder.ins().brif(low3, slow, &[], nonzero_b, &[]);
        self.enter(nonzero_b);
        self.builder.ins().brif(coll, type_b, &[], slow, &[]);
        self.enter(type_b);
        let ty = self.builder.ins().load(types::I8, M::trusted(), coll, 0);
        let record = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_RECORD);
        self.builder.ins().brif(record, record_b, &[], other_b, &[]);
        self.enter(other_b);
        let map = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_MAP);
        self.builder.ins().brif(map, map_b, &[], slow, &[]);
    }

    /// Emits from `block` the read of a record `coll` with declared fields
    /// whose keys all sit in the tail node of their vector; a record of no
    /// fields, of keys in a trie, or without the field calls the runtime.
    fn record_read(&mut self, block: Block, coll: CValue, site: Site) {
        let keys_b = self.builder.create_block();
        let tail_b = self.builder.create_block();
        self.enter(block);
        let count = self.load_word(coll, REC_N);
        let fields = self.builder.ins().icmp_imm_s(IntCC::NotEqual, count, 0);
        self.builder.ins().brif(fields, keys_b, &[], site.slow, &[]);

        self.enter(keys_b);
        let keys = self.load_word(coll, REC_KEYS);
        let tail_len = self.load_word(keys, PV_TAILLEN);
        let in_tail = self.builder.ins().icmp(IntCC::Equal, tail_len, count);
        self.builder
            .ins()
            .brif(in_tail, tail_b, &[], site.slow, &[]);

        self.enter(tail_b);
        let node = self.load_word(keys, PV_TAIL);
        let entries = Entries {
            count,
            keys: self.builder.ins().iadd_imm_s(node, i64::from(VNODE_SLOTS)),
            values: ValueAt::Base(self.builder.ins().iadd_imm_s(coll, i64::from(REC_VALS))),
            shift: 3,
            missing: site.slow,
        };
        self.entries_read(entries, site);
    }

    /// Emits from `block` the read of an array map `coll`, whose entries are
    /// key-value pairs; a missing key gives nil.
    fn map_read(&mut self, block: Block, coll: CValue, site: Site) {
        let absent_b = self.builder.create_block();
        self.enter(block);
        let count = self.load_word(coll, MAP_N);
        let keys = self.builder.ins().iadd_imm_s(coll, i64::from(MAP_KV));
        let entries = Entries {
            count,
            keys,
            values: ValueAt::AfterKey(8),
            shift: 4,
            missing: absent_b,
        };
        self.entries_read(entries, site);
        self.enter(absent_b);
        let nil = self.konst(NIL);
        self.builder.ins().jump(site.merge, &[nil.into()]);
    }

    /// Emits from the current block the read at the remembered index, when it
    /// is below the count and holds the keyword, and the scan otherwise; a
    /// read jumps to the merge block with the value.
    fn entries_read(&mut self, entries: Entries, site: Site) {
        let probe_b = self.builder.create_block();
        let hit_b = self.builder.create_block();
        let rescan_b = self.builder.create_block();

        let index = self.load_word(site.cell, 0);
        let below = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedLessThan, index, entries.count);
        self.builder.ins().brif(below, probe_b, &[], rescan_b, &[]);

        self.enter(probe_b);
        let address = self.entry_address(entries.keys, index, entries.shift);
        let found = self.load_word(address, 0);
        let same = self.builder.ins().icmp(IntCC::Equal, found, site.key);
        self.builder.ins().brif(same, hit_b, &[], rescan_b, &[]);

        self.enter(hit_b);
        self.read_value(entries, (index, address), site.merge);

        self.enter(rescan_b);
        self.scan(entries, site);
    }

    /// Emits from the current block the scan of the keys from index zero: at
    /// the keyword it stores the index in the cell and reads the value; past
    /// the count it goes to the missing block.
    fn scan(&mut self, entries: Entries, site: Site) {
        let scan_b = self.builder.create_block();
        self.builder.append_block_param(scan_b, types::I64);
        let test_b = self.builder.create_block();
        let found_b = self.builder.create_block();
        let next_b = self.builder.create_block();
        let zero = self.builder.ins().iconst(types::I64, 0);
        self.builder.ins().jump(scan_b, &[zero.into()]);

        self.builder.switch_to_block(scan_b);
        let index = self.builder.block_params(scan_b)[0];
        let past = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, index, entries.count);
        self.builder
            .ins()
            .brif(past, entries.missing, &[], test_b, &[]);

        self.enter(test_b);
        let address = self.entry_address(entries.keys, index, entries.shift);
        let found = self.load_word(address, 0);
        let same = self.builder.ins().icmp(IntCC::Equal, found, site.key);
        self.builder.ins().brif(same, found_b, &[], next_b, &[]);

        self.enter(found_b);
        self.builder.ins().store(M::trusted(), index, site.cell, 0);
        self.read_value(entries, (index, address), site.merge);

        self.enter(next_b);
        let next = self.builder.ins().iadd_imm_s(index, 1);
        self.builder.ins().jump(scan_b, &[next.into()]);
        self.builder.seal_block(scan_b);
    }

    /// Reads the value of the entry at `index`, whose key is at `address`,
    /// and jumps to `merge` with it.
    fn read_value(&mut self, entries: Entries, (index, address): (CValue, CValue), merge: Block) {
        let value = match entries.values {
            ValueAt::AfterKey(offset) => self.load_word(address, offset),
            ValueAt::Base(base) => {
                let at = self.entry_address(base, index, entries.shift);
                self.load_word(at, 0)
            }
        };
        self.builder.ins().jump(merge, &[value.into()]);
    }

    /// The address of a new index cell for one site, or `None` when the
    /// object module rejects the data object, in which case the site keeps
    /// the plain call.
    fn field_index_cell(&mut self) -> Option<CValue> {
        let id = self.declare_index_cell()?;
        let global = self.data_ref(id);
        Some(self.builder.ins().symbol_value(self.ptr, global))
    }

    /// Declares and defines an anonymous, writable, zero-initialized word.
    fn declare_index_cell(&mut self) -> Option<DataId> {
        let id = self.module.declare_anonymous_data(true, false).ok()?;
        let mut description = DataDescription::new();
        description.define_zeroinit(8);
        description.set_align(8);
        self.module.define_data(id, &description).ok()?;
        Some(id)
    }

    /// The word at byte `offset` of `base`.
    fn load_word(&mut self, base: CValue, offset: i32) -> CValue {
        self.builder
            .ins()
            .load(types::I64, M::trusted(), base, offset)
    }

    /// The address of entry `index` of the entries at `base` spaced by
    /// `1 << shift` bytes.
    fn entry_address(&mut self, base: CValue, index: CValue, shift: i64) -> CValue {
        let scaled = self.builder.ins().ishl_imm_s(index, shift);
        self.builder.ins().iadd(base, scaled)
    }

    /// Switches to `block`, whose predecessors are all emitted, and seals it.
    fn enter(&mut self, block: Block) {
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
    }
}
