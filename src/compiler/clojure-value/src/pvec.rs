//! Persistent vector of the bootstrap interpreter (#1279).
//!
//! The layout of `clojure.lang.PersistentVector` and of the C runtime's
//! vectors: a 32-way trie of full leaves plus a tail of at most 32 values.
//! `push`, `set` and `pop` copy one root-to-leaf path, O(log₃₂ n); `get` walks
//! it. Clones share structure through [`Rc`], so a value is immutable once
//! built.
//!
//! INVARIANT: every leaf in the trie holds exactly [`WIDTH`] values; the tail
//! holds the last `len - tail_offset` values, between 1 and [`WIDTH`] when the
//! vector is not empty; `shift` is the level of the root's children times
//! [`BITS`], at least [`BITS`].

use crate::Value;
use std::fmt;
use std::rc::Rc;

/// Index bits consumed by each trie level.
const BITS: u32 = 5;
/// Children of a branch and values of a leaf.
const WIDTH: usize = 1 << BITS;
/// The index bits of one level.
const MASK: usize = WIDTH - 1;

/// A trie node: a branch of subtries, or a leaf of [`WIDTH`] values.
enum Node {
    Branch(Vec<Rc<Node>>),
    Leaf(Vec<Value>),
}

/// An immutable vector with structural sharing.
#[derive(Clone)]
pub struct PVec {
    len: usize,
    shift: u32,
    root: Rc<Node>,
    tail: Rc<Vec<Value>>,
}

impl Default for PVec {
    fn default() -> Self {
        PVec::new()
    }
}

impl PVec {
    /// The empty vector.
    pub fn new() -> PVec {
        PVec {
            len: 0,
            shift: BITS,
            root: Rc::new(Node::Branch(Vec::new())),
            tail: Rc::new(Vec::new()),
        }
    }

    /// The number of values.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the vector has no values.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The index of the tail's first value.
    fn tail_offset(&self) -> usize {
        if self.len < WIDTH {
            0
        } else {
            ((self.len - 1) >> BITS) << BITS
        }
    }

    /// The leaf or tail that holds index `i`, which must be below `len`.
    fn chunk(&self, i: usize) -> &[Value] {
        if i >= self.tail_offset() {
            return &self.tail;
        }
        let mut node = &*self.root;
        let mut level = self.shift;
        loop {
            match node {
                Node::Branch(children) => {
                    node = &children[(i >> level) & MASK];
                    level = level.saturating_sub(BITS);
                }
                Node::Leaf(values) => return values,
            }
        }
    }

    /// The value at `index`, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<&Value> {
        (index < self.len).then(|| &self.chunk(index)[index & MASK])
    }

    /// The first value.
    pub fn first(&self) -> Option<&Value> {
        self.get(0)
    }

    /// The last value.
    pub fn last(&self) -> Option<&Value> {
        self.len.checked_sub(1).and_then(|i| self.get(i))
    }

    /// The values in order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Value> + Clone + '_ {
        let chunks = self.len.div_ceil(WIDTH);
        (0..chunks).flat_map(move |c| self.chunk(c * WIDTH).iter())
    }

    /// The values as a new `Vec`.
    pub fn to_vec(&self) -> Vec<Value> {
        self.iter().cloned().collect()
    }

    /// Whether `self` and `other` are the same allocation.
    pub fn ptr_eq(&self, other: &PVec) -> bool {
        self.len == other.len
            && Rc::ptr_eq(&self.root, &other.root)
            && Rc::ptr_eq(&self.tail, &other.tail)
    }

    /// The addresses of the root and the tail: equal for clones, and
    /// different for any vector derived from this one while both live, so
    /// it identifies the shared storage.
    pub fn identity(&self) -> (usize, usize) {
        (
            Rc::as_ptr(&self.root) as usize,
            Rc::as_ptr(&self.tail) as usize,
        )
    }

    /// `conj`: the vector with `value` appended.
    pub fn push(&self, value: Value) -> PVec {
        if self.len - self.tail_offset() < WIDTH {
            let mut tail = (*self.tail).clone();
            tail.push(value);
            return PVec {
                len: self.len + 1,
                tail: Rc::new(tail),
                ..self.clone()
            };
        }
        let leaf = Rc::new(Node::Leaf((*self.tail).clone()));
        let (root, shift) = if (self.len >> BITS) > (1 << self.shift) {
            let grown = vec![Rc::clone(&self.root), new_path(self.shift, leaf)];
            (Rc::new(Node::Branch(grown)), self.shift + BITS)
        } else {
            (
                push_tail(self.len, self.shift, &self.root, leaf),
                self.shift,
            )
        };
        PVec {
            len: self.len + 1,
            shift,
            root,
            tail: Rc::new(vec![value]),
        }
    }

    /// `assoc`: the vector with `value` at `index`, or `None` past the end.
    pub fn set(&self, index: usize, value: Value) -> Option<PVec> {
        if index >= self.len {
            return None;
        }
        if index >= self.tail_offset() {
            let mut tail = (*self.tail).clone();
            tail[index & MASK] = value;
            return Some(PVec {
                tail: Rc::new(tail),
                ..self.clone()
            });
        }
        let root = assoc_in(self.shift, &self.root, index, value);
        Some(PVec {
            root,
            ..self.clone()
        })
    }

    /// `pop`: the vector without its last value, or `None` when empty.
    pub fn pop(&self) -> Option<PVec> {
        match self.len {
            0 => return None,
            1 => return Some(PVec::new()),
            _ => {}
        }
        if self.len - self.tail_offset() > 1 {
            let mut tail = (*self.tail).clone();
            tail.pop();
            return Some(PVec {
                len: self.len - 1,
                tail: Rc::new(tail),
                ..self.clone()
            });
        }
        let tail = Rc::new(self.chunk(self.len - 2).to_vec());
        let root = pop_tail(self.len, self.shift, &self.root)
            .unwrap_or_else(|| Rc::new(Node::Branch(Vec::new())));
        Some(lowered(self.len - 1, self.shift, root, tail))
    }
}

/// A vector of `len` values whose root lost a level when it kept one child.
fn lowered(len: usize, shift: u32, root: Rc<Node>, tail: Rc<Vec<Value>>) -> PVec {
    match &*root {
        Node::Branch(children) if shift > BITS && children.len() == 1 => PVec {
            len,
            shift: shift - BITS,
            root: Rc::clone(&children[0]),
            tail,
        },
        _ => PVec {
            len,
            shift,
            root,
            tail,
        },
    }
}

/// A chain of single-child branches from `level` down to `node`.
fn new_path(level: u32, node: Rc<Node>) -> Rc<Node> {
    if level == 0 {
        return node;
    }
    Rc::new(Node::Branch(vec![new_path(level - BITS, node)]))
}

/// `parent` at `level` with the full `leaf` added as the last leaf of a
/// vector of `len` values (the count before the push).
fn push_tail(len: usize, level: u32, parent: &Node, leaf: Rc<Node>) -> Rc<Node> {
    let Node::Branch(children) = parent else {
        return leaf; // INVARIANT: a level above 0 is a branch.
    };
    let index = ((len - 1) >> level) & MASK;
    let mut children = children.clone();
    let child = match (level == BITS, children.get(index)) {
        (true, _) => leaf,
        (false, Some(child)) => push_tail(len, level - BITS, child, leaf),
        (false, None) => new_path(level - BITS, leaf),
    };
    match index < children.len() {
        true => children[index] = child,
        false => children.push(child),
    }
    Rc::new(Node::Branch(children))
}

/// `node` at `level` with `value` at `index`.
fn assoc_in(level: u32, node: &Node, index: usize, value: Value) -> Rc<Node> {
    match node {
        Node::Leaf(values) => {
            let mut values = values.clone();
            values[index & MASK] = value;
            Rc::new(Node::Leaf(values))
        }
        Node::Branch(children) => {
            let slot = (index >> level) & MASK;
            let mut children = children.clone();
            children[slot] = assoc_in(level.saturating_sub(BITS), &children[slot], index, value);
            Rc::new(Node::Branch(children))
        }
    }
}

/// `node` at `level` without the last leaf of a vector of `len` values, or
/// `None` when that leaves it empty.
fn pop_tail(len: usize, level: u32, node: &Node) -> Option<Rc<Node>> {
    let Node::Branch(children) = node else {
        return None;
    };
    let index = ((len - 2) >> level) & MASK;
    let mut children = children.clone();
    if level > BITS {
        match pop_tail(len, level - BITS, &children[index]) {
            Some(child) => children[index] = child,
            None if index == 0 => return None,
            None => children.truncate(index),
        }
    } else if index == 0 {
        return None;
    } else {
        children.truncate(index);
    }
    Some(Rc::new(Node::Branch(children)))
}

impl From<Vec<Value>> for PVec {
    /// Builds the trie bottom-up: full leaves, then branches of [`WIDTH`].
    fn from(values: Vec<Value>) -> PVec {
        let len = values.len();
        if len <= WIDTH {
            return PVec {
                tail: Rc::new(values),
                len,
                ..PVec::new()
            };
        }
        let tail_start = ((len - 1) >> BITS) << BITS;
        let mut values = values;
        let tail = values.split_off(tail_start);
        let mut nodes: Vec<Rc<Node>> = values
            .chunks(WIDTH)
            .map(|leaf| Rc::new(Node::Leaf(leaf.to_vec())))
            .collect();
        let mut shift = BITS;
        while nodes.len() > WIDTH {
            nodes = nodes
                .chunks(WIDTH)
                .map(|group| Rc::new(Node::Branch(group.to_vec())))
                .collect();
            shift += BITS;
        }
        PVec {
            len,
            shift,
            root: Rc::new(Node::Branch(nodes)),
            tail: Rc::new(tail),
        }
    }
}

impl FromIterator<Value> for PVec {
    fn from_iter<I: IntoIterator<Item = Value>>(items: I) -> PVec {
        PVec::from(items.into_iter().collect::<Vec<_>>())
    }
}

impl std::ops::Index<usize> for PVec {
    type Output = Value;

    /// The value at `index`.
    ///
    /// # Panics
    ///
    /// Panics past the end, as slice indexing does.
    fn index(&self, index: usize) -> &Value {
        match self.get(index) {
            Some(value) => value,
            None => panic!("PVec: índice {index} fora de {}", self.len),
        }
    }
}

impl PartialEq for PVec {
    fn eq(&self, other: &PVec) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl fmt::Debug for PVec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
#[path = "../tests/unit/pvec/mod.rs"]
mod tests;
