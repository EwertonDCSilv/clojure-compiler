//! The `clojure.lang` value classes of the registry whose instances are native
//! values: map entries, seq iterators, persistent queues, ratios,
//! functions, multimethods, pending values, and `clojure.lang.RT`'s statics. The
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
    superclass: Some("java.util.Iterator"),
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

/// `clojure.lang.AFunction`: native functions, whose protocol method cache
/// `.__methodImplCache` schema.macros reads (#1345) is always nil, since
/// native protocol dispatch keeps no cache in the function; its one-argument
/// form is the `set!` of that cache, which stores nothing.
const AFUNCTION: HostClass = HostClass {
    name: "clojure.lang.AFunction",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("__methodImplCache", 0), ("__methodImplCache", 1)],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.MultiFn`: the function a top-level `defmulti` defines, with
/// the `.getMethod` and `.dispatchFn` clojure.spec.alpha's `multi-spec` calls
/// on a multimethod read from a Var (#1347).
const MULTI_FN: HostClass = HostClass {
    name: "clojure.lang.MultiFn",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("getMethod", 1), ("dispatchFn", 0)],
    superclass: Some("clojure.lang.AFunction"),
    constructor_family: None,
};

/// `clojure.lang.RT`: the statics `map`, `nextID` and `baseLoader`, and the
/// mutable static field `checkSpecAsserts` that clojure.spec.alpha reads and
/// changes with `set!`, through its one-argument static (#1353).
const RT: HostClass = HostClass {
    name: "clojure.lang.RT",
    constructors: &[],
    statics: &[
        ("map", 1),
        ("nextID", 0),
        ("baseLoader", 0),
        ("checkSpecAsserts", 1),
    ],
    fields: &["checkSpecAsserts"],
    methods: &[],
    superclass: None,
    constructor_family: None,
};

/// `clojure.lang.IPending`: the delays, futures, LazySeqs and Iterates whose
/// `.isRealized` fipp.ednize reads (#1351), as `realized?` does; the
/// `instance?` test is the core predicate `__cljn-pending?`.
const IPENDING: HostClass = HostClass {
    name: "clojure.lang.IPending",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[("isRealized", 0)],
    superclass: None,
    constructor_family: None,
};

/// The `clojure.lang` value classes of the registry.
pub(super) static CLASSES: [HostClass; 8] = [
    MAP_ENTRY,
    SEQ_ITERATOR,
    PERSISTENT_QUEUE,
    RATIO,
    AFUNCTION,
    MULTI_FN,
    RT,
    IPENDING,
];
