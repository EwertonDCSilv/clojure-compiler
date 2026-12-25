//! Hash array mapped trie behind [`crate::PMap`] and [`crate::PSet`] (#1279).
//!
//! The trie of `clojure.lang.PersistentHashMap` and of the C runtime's
//! `40_hash_collections.c`: keys are placed by [`hasheq`], five bits per level
//! from the low bits; a node keeps its slots in bit order, keys of equal hash
//! share a collision node in insertion order, and the `nil` key lives beside
//! the trie and iterates first. Iteration therefore follows the JVM's order,
//! which [`crate::in_hash_order`] also computes. Updates copy one path,
//! O(log₃₂ n).
//!
//! INVARIANT: a bitmap node has one slot per set bit, in bit order; a
//! collision node holds pairs of one hash, at least one; no node is empty.

use crate::{hasheq, Value};
use std::rc::Rc;

/// Hash bits consumed by each trie level.
const BITS: u32 = 5;
/// The hash bits of one level.
const MASK: u32 = (1 << BITS) - 1;

/// A trie node.
#[derive(Clone)]
enum Node {
    /// Slots for the set bits of `bitmap`, in bit order.
    Bitmap { bitmap: u32, slots: Vec<Slot> },
    /// Pairs whose keys share `hash`, in insertion order.
    Collision {
        hash: u32,
        pairs: Vec<(Value, Value)>,
    },
}

/// One slot of a bitmap node.
#[derive(Clone)]
enum Slot {
    Entry(Value, Value),
    Node(Rc<Node>),
}

/// An immutable hash trie of key-value pairs.
#[derive(Clone, Default)]
pub(crate) struct Hamt {
    len: usize,
    /// The pair of the `nil` key, outside the trie.
    nil: Option<Rc<(Value, Value)>>,
    root: Option<Rc<Node>>,
}

/// The trie hash of `key`.
fn hash_of(key: &Value) -> u32 {
    hasheq(key) as u32
}

/// The bit of `hash` at the level of `shift`.
fn bit_at(hash: u32, shift: u32) -> u32 {
    1 << ((hash >> shift) & MASK)
}

/// The slot index of `bit` in `bitmap`.
fn index_of(bitmap: u32, bit: u32) -> usize {
    (bitmap & (bit - 1)).count_ones() as usize
}

impl Hamt {
    /// The number of pairs.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// The value of `key`, if present.
    pub(crate) fn get(&self, key: &Value) -> Option<&Value> {
        self.entry(key).map(|(_, v)| v)
    }

    /// The stored key equal to `key` and its value, if present.
    pub(crate) fn entry(&self, key: &Value) -> Option<(&Value, &Value)> {
        if matches!(key.unmeta(), Value::Nil) {
            return self.nil.as_deref().map(|(k, v)| (k, v));
        }
        find(self.root.as_deref()?, 0, hash_of(key), key)
    }

    /// The trie with `key` mapped to `value`; an existing key keeps its place.
    pub(crate) fn assoc(&self, key: Value, value: Value) -> Hamt {
        if matches!(key.unmeta(), Value::Nil) {
            let len = self.len + usize::from(self.nil.is_none());
            return Hamt {
                len,
                nil: Some(Rc::new((key, value))),
                root: self.root.clone(),
            };
        }
        let hash = hash_of(&key);
        let (root, added) = match self.root.as_deref() {
            None => (leaf_node(hash, key, value), true),
            Some(root) => insert(root, 0, hash, key, value),
        };
        Hamt {
            len: self.len + usize::from(added),
            nil: self.nil.clone(),
            root: Some(root),
        }
    }

    /// The trie without `key`; `self` when it is absent.
    pub(crate) fn dissoc(&self, key: &Value) -> Hamt {
        if matches!(key.unmeta(), Value::Nil) {
            return match self.nil {
                None => self.clone(),
                Some(_) => Hamt {
                    len: self.len - 1,
                    nil: None,
                    root: self.root.clone(),
                },
            };
        }
        let Some(root) = self.root.as_deref() else {
            return self.clone();
        };
        match remove(root, 0, hash_of(key), key) {
            None => self.clone(),
            Some(root) => Hamt {
                len: self.len - 1,
                nil: self.nil.clone(),
                root,
            },
        }
    }

    /// The addresses of the nil pair and the root, 0 when absent: equal for
    /// clones, different for a trie derived from this one while both live.
    pub(crate) fn identity(&self) -> (usize, usize) {
        let nil = self
            .nil
            .as_ref()
            .map_or(0, |pair| Rc::as_ptr(pair) as usize);
        let root = self
            .root
            .as_ref()
            .map_or(0, |root| Rc::as_ptr(root) as usize);
        (nil, root)
    }

    /// Whether `self` and `other` share their nil pair and root.
    pub(crate) fn ptr_eq(&self, other: &Hamt) -> bool {
        let same_nil = match (&self.nil, &other.nil) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let same_root = match (&self.root, &other.root) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.len == other.len && same_nil && same_root
    }

    /// The pairs in the JVM's iteration order: `nil` first, then the trie.
    pub(crate) fn iter(&self) -> Iter<'_> {
        Iter {
            nil: self.nil.as_deref(),
            stack: self
                .root
                .as_deref()
                .map(|root| vec![(root, 0)])
                .unwrap_or_default(),
        }
    }
}

/// A bitmap node of the one pair `key`, `value`.
fn leaf_node(hash: u32, key: Value, value: Value) -> Rc<Node> {
    Rc::new(Node::Bitmap {
        bitmap: bit_at(hash, 0),
        slots: vec![Slot::Entry(key, value)],
    })
}

/// The pair of `key`, of hash `hash`, under `node` at `shift`.
fn find<'a>(node: &'a Node, shift: u32, hash: u32, key: &Value) -> Option<(&'a Value, &'a Value)> {
    match node {
        Node::Collision { pairs, .. } => pairs.iter().find(|(k, _)| k == key).map(|(k, v)| (k, v)),
        Node::Bitmap { bitmap, slots } => {
            let bit = bit_at(hash, shift);
            if bitmap & bit == 0 {
                return None;
            }
            match &slots[index_of(*bitmap, bit)] {
                Slot::Entry(k, v) => (k == key).then_some((k, v)),
                Slot::Node(child) => find(child, shift + BITS, hash, key),
            }
        }
    }
}

/// `node` at `shift` with `key` mapped to `value`, and whether the key is new.
fn insert(node: &Node, shift: u32, hash: u32, key: Value, value: Value) -> (Rc<Node>, bool) {
    match node {
        Node::Collision {
            hash: shared,
            pairs,
        } if *shared == hash => {
            let mut pairs = pairs.clone();
            let added = upsert(&mut pairs, key, value);
            (Rc::new(Node::Collision { hash, pairs }), added)
        }
        Node::Collision { hash: shared, .. } => {
            let wrapper = Node::Bitmap {
                bitmap: bit_at(*shared, shift),
                slots: vec![Slot::Node(Rc::new(node.clone()))],
            };
            insert(&wrapper, shift, hash, key, value)
        }
        Node::Bitmap { bitmap, slots } => {
            insert_into_bitmap((*bitmap, slots), shift, hash, key, value)
        }
    }
}

/// A bitmap node (`bitmap`, `slots`) at `shift` with `key` mapped to `value`.
fn insert_into_bitmap(
    (bitmap, slots): (u32, &[Slot]),
    shift: u32,
    hash: u32,
    key: Value,
    value: Value,
) -> (Rc<Node>, bool) {
    let bit = bit_at(hash, shift);
    let index = index_of(bitmap, bit);
    let mut slots = slots.to_vec();
    if bitmap & bit == 0 {
        slots.insert(index, Slot::Entry(key, value));
        let node = Node::Bitmap {
            bitmap: bitmap | bit,
            slots,
        };
        return (Rc::new(node), true);
    }
    let added = match &slots[index] {
        Slot::Node(child) => {
            let (child, added) = insert(child, shift + BITS, hash, key, value);
            slots[index] = Slot::Node(child);
            added
        }
        Slot::Entry(k, _) if *k == key => {
            slots[index] = Slot::Entry(k.clone(), value);
            false
        }
        Slot::Entry(k, v) => {
            let child = merge(shift + BITS, (k.clone(), v.clone()), (hash, key, value));
            slots[index] = Slot::Node(child);
            true
        }
    };
    (Rc::new(Node::Bitmap { bitmap, slots }), added)
}

/// A node at `shift` holding the existing pair `old` and the new pair of
/// `hash`: a collision node when the hashes are equal, as the JVM's
/// `createNode`, else bitmap nodes down to the first level they differ at.
fn merge(shift: u32, old: (Value, Value), new: (u32, Value, Value)) -> Rc<Node> {
    let old_hash = hash_of(&old.0);
    let (hash, key, value) = new;
    if old_hash == hash {
        let pairs = vec![old, (key, value)];
        return Rc::new(Node::Collision { hash, pairs });
    }
    let node = Node::Bitmap {
        bitmap: bit_at(old_hash, shift),
        slots: vec![Slot::Entry(old.0, old.1)],
    };
    insert(&node, shift, hash, key, value).0
}

/// Replaces the value of `key` in `pairs` or appends the pair; whether it
/// was appended.
fn upsert(pairs: &mut Vec<(Value, Value)>, key: Value, value: Value) -> bool {
    match pairs.iter_mut().find(|(k, _)| *k == key) {
        Some(pair) => {
            pair.1 = value;
            false
        }
        None => {
            pairs.push((key, value));
            true
        }
    }
}

/// `node` at `shift` without `key`: `None` when the key is absent, else the
/// remaining node, `None` inside when nothing remains.
fn remove(node: &Node, shift: u32, hash: u32, key: &Value) -> Option<Option<Rc<Node>>> {
    match node {
        Node::Collision {
            hash: shared,
            pairs,
        } => {
            let position = pairs.iter().position(|(k, _)| k == key)?;
            let mut pairs = pairs.clone();
            pairs.remove(position);
            Some(Some(collision_rest(*shared, pairs)))
        }
        Node::Bitmap { bitmap, slots } => {
            let bit = bit_at(hash, shift);
            if bitmap & bit == 0 {
                return None;
            }
            let index = index_of(*bitmap, bit);
            let rest = match &slots[index] {
                Slot::Entry(k, _) if k == key => None,
                Slot::Entry(..) => return None,
                Slot::Node(child) => remove(child, shift + BITS, hash, key)?,
            };
            Some(without_slot((*bitmap, slots), bit, index, rest))
        }
    }
}

/// A collision node of `hash` with its remaining `pairs`, at least one.
fn collision_rest(hash: u32, pairs: Vec<(Value, Value)>) -> Rc<Node> {
    Rc::new(Node::Collision { hash, pairs })
}

/// The bitmap node (`bitmap`, `slots`) with slot `index` (bit `bit`)
/// replaced by `rest`, or removed when `rest` is `None`; `None` when the
/// node becomes empty.
fn without_slot(
    (bitmap, slots): (u32, &[Slot]),
    bit: u32,
    index: usize,
    rest: Option<Rc<Node>>,
) -> Option<Rc<Node>> {
    let mut slots = slots.to_vec();
    match rest {
        Some(child) => {
            slots[index] = Slot::Node(child);
            Some(Rc::new(Node::Bitmap { bitmap, slots }))
        }
        None if bitmap == bit => None,
        None => {
            slots.remove(index);
            Some(Rc::new(Node::Bitmap {
                bitmap: bitmap ^ bit,
                slots,
            }))
        }
    }
}

/// Depth-first iterator over a hash trie's pairs.
#[derive(Clone)]
pub(crate) struct Iter<'a> {
    nil: Option<&'a (Value, Value)>,
    /// Nodes being walked and the next slot or pair of each.
    stack: Vec<(&'a Node, usize)>,
}

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a Value, &'a Value);

    fn next(&mut self) -> Option<Self::Item> {
        if let Some((k, v)) = self.nil.take() {
            return Some((k, v));
        }
        loop {
            let (node, position) = self.stack.last_mut()?;
            let index = *position;
            *position += 1;
            let node: &'a Node = node;
            match node {
                Node::Collision { pairs, .. } => match pairs.get(index) {
                    Some((k, v)) => return Some((k, v)),
                    None => {
                        self.stack.pop();
                    }
                },
                Node::Bitmap { slots, .. } => match slots.get(index) {
                    Some(Slot::Entry(k, v)) => return Some((k, v)),
                    Some(Slot::Node(child)) => self.stack.push((child, 0)),
                    None => {
                        self.stack.pop();
                    }
                },
            }
        }
    }
}
