//! The `clojure.lang` value classes of the registry whose instances are native
//! values: map entries, seq iterators, persistent queues and ratios. The
//! compiled core implements every member (`__cljn-host-*`).

use super::HostClass;

/// `clojure.lang.MapEntry`: `(MapEntry. k v)` is the native `[k v]` entry
/// vector (RUNTIME_SPEC), so `key` and `val` apply (#453).
const MAP_ENTRY: HostClass = HostClass {
    name: "clojure.lang.MapEntry",
    constructors: &[2],
    statics: &[],
    fields: &[],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.SeqIterator`: a `java.util.Iterator` over a seq, with
/// `hasNext` and `next` (#1079); written by its full name.
const SEQ_ITERATOR: HostClass = HostClass {
    name: "clojure.lang.SeqIterator",
    constructors: &[1],
    statics: &[],
    fields: &[],
    methods: &[("hasNext", 0), ("next", 0)],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.PersistentQueue`, for its `EMPTY` field (#363): a FIFO queue
/// that `conj`, `peek`, `pop` and the sequence functions accept.
const PERSISTENT_QUEUE: HostClass = HostClass {
    name: "clojure.lang.PersistentQueue",
    constructors: &[],
    statics: &[],
    fields: &["EMPTY"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.Ratio`: the native ratio, whose `numerator` and
/// `denominator` fields are read as `(. r numerator)` or `(.numerator r)`, as
/// clojure.math.numeric-tower does (#1304).
const RATIO: HostClass = HostClass {
    name: "clojure.lang.Ratio",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("numerator", 0), ("denominator", 0)],
    superclass: None,
    constructor_family: None,
};

/// The `clojure.lang` value classes of the registry.
pub(super) static CLASSES: [HostClass; 4] = [MAP_ENTRY, SEQ_ITERATOR, PERSISTENT_QUEUE, RATIO];
