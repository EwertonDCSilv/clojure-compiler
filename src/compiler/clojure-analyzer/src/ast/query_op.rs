//! Runtime query operations of the backend AST ([`QueryOp`]): type predicates,
//! dispatch keys, identity and the other fixed-arity runtime calls that
//! `primitives` resolves by name and `clojure-codegen` lowers to one `cljn_*`
//! call each. Split from `ast.rs` to keep that module within its size limit.

/// Runtime type queries and the `gensym` counter (issue #290).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryOp {
    /// `(fn? x)`: whether `x` is a function object.
    FnP,
    /// `(sorted? x)`: whether `x` is a sorted map or set.
    SortedP,
    /// `(set? x)`: whether `x` is a set, hashed or sorted (issue #308).
    SetP,
    /// `(satisfies? P x)`, lowered with the protocol's first method id.
    Satisfies,
    /// `__cljn-gensym-next`: the next number of the program-wide gensym counter.
    GensymNext,
    /// `__cljn-random-uuid`: the canonical text of a fresh random version-4
    /// UUID (#747).
    RandomUuid,
    /// `__cljn-uuid-parse`: the canonical text of a UUID string, or the
    /// `[class-code message]` of the exception `UUID/fromString` throws (#896).
    UuidParse,
    /// `__cljn-type-key`: the runtime dispatch key of a value, the record name
    /// keyword for records and a fixnum for built-in types (issue #313).
    TypeKey,
    /// `__cljn-class-code`: the type key with concrete map and set classes (#417).
    ClassCode,
    /// Internal numeric zero predicate across all supported representations.
    ZeroP,
    /// Internal sequence conversion, preserving lazy realization.
    Seq,
    /// Construct a lazy sequence from a compiler-generated thunk.
    LazySeq,
    /// Deferred filtering of a collection by an IFn predicate.
    LazyFilter,
    /// `__cljn-lazy-range`: a pending native range of fixnum start, end and
    /// step, realized 32 items at a time, or nil for other numbers (#1515).
    LazyRange,
    /// `__cljn-class-isa?`: whether one class name symbol is another or one of
    /// its JVM superclasses or interfaces (#417).
    ClassIsa,
    /// `__cljn-map-entry`: the map entry `[k v]`, a clojure.lang.MapEntry for
    /// `class` and protocol dispatch, as `find` and `MapEntry.` return (#1116).
    MapEntry,
    /// `identical?`: reference identity, or value for immediates and keywords (#349).
    Identical,
    /// `__cljn-persistent-vector?`: whether a value is a persistent vector, not a
    /// transient one; `reduce` dispatches on it once per call (#484).
    PersistentVectorP,
    /// `__cljn-vec-meta`: read the metadata of a persistent vector.
    VecMeta,
    /// `__cljn-vec-with-meta`: copy the vector wrapper with new metadata.
    VecWithMeta,
    /// `__cljn-subvec`: copy the elements `[start, end)` of a persistent vector,
    /// fixnum bounds the compiled core's `subvec` has checked (#1478).
    Subvec,
    /// `__cljn-bit-and`: two's-complement AND of two 64-bit Longs (#859,
    /// #890).
    BitAnd,
    /// `__cljn-bits`: the bit operation numbered by its first argument over
    /// two 64-bit Longs, the second being a shift distance or bit index for
    /// the shifts and single-bit operations (ADR-0026, #890).
    Bits,
    /// `long`: `clojure.lang.RT/longCast`, which may return a boxed Long, so
    /// its result is not a known fixnum (ADR-0026, #890).
    LongOf,
    /// `unchecked-long`: the low 64 bits of a number, as `Number.longValue`
    /// (#890).
    UncheckedLong,
    /// `unchecked-int`: the low 32 bits of a number, as
    /// `RT/uncheckedIntCast` (#890).
    UncheckedInt,
    /// `__cljn-long-from-halves`: the Long of a signed high and an unsigned low
    /// 32-bit half, how an integer literal outside the fixnum range is built
    /// (ADR-0026, #888).
    LongFromHalves,
    /// `__cljn-bigint-parse`: the `clojure.lang.BigInt`, or with a truthy third
    /// argument the `java.math.BigInteger`, that a string spells in a radix of
    /// 2 to 36; nil for malformed text (ADR-0027, #909).
    BigIntParse,
    /// `__cljn-integer-to-string`: the text of an integer in a radix, with a
    /// radix outside 2 to 36 meaning 10, as `BigInteger.toString(radix)` and
    /// `Long.toString(n, radix)` (ADR-0027, #910).
    IntegerToString,
    /// `__cljn-promoting-arith`: `+'`, `-'` or `*'` (operation code 0, 1 or 2)
    /// of two numbers, where Long overflow gives a `clojure.lang.BigInt`
    /// (ADR-0027, #911).
    PromotingArith,
    /// `__cljn-double-to-integer`: the integer part of a finite double, read
    /// from its shortest decimal digits, as a `clojure.lang.BigInt` or, with a
    /// truthy second argument, a `java.math.BigInteger`; nil for NaN and the
    /// infinities (ADR-0027, #911).
    DoubleToInteger,
    /// `__cljn-ratio-part`: the numerator (part 0) or denominator (part 1) of
    /// a `clojure.lang.Ratio` as a `java.math.BigInteger`; nil for any other
    /// value (ADR-0027, #912).
    RatioPart,
    /// `__cljn-sorted-empty-by`: an empty sorted map (kind 0) or set (kind 1)
    /// ordered by a comparator function, or naturally for nil, or an empty
    /// copy of a sorted collection's type and comparator (#1103).
    SortedEmptyBy,
    /// `__cljn-sorted-comparator`: the comparator function of a sorted map or
    /// set, or nil for natural order and for any other value (#1132).
    SortedComparator,
    /// `__cljn-to-bigdec`: a number or string as a `java.math.BigDecimal`, as
    /// `bigdec` converts it; nil for any other value (ADR-0027, #914).
    ToBigDec,
    /// `__cljn-bigdec-integer`: the integer part of a `java.math.BigDecimal`,
    /// truncated toward zero, as a `java.math.BigInteger`; nil for any other
    /// value (ADR-0027, #914).
    BigDecInteger,
    /// `__cljn-math`: the `java.lang.Math` operation numbered by its first
    /// argument over the double values of the other two (#996).
    Math,
    /// `__cljn-hasheq`: the JVM hash operation numbered by its first argument
    /// over the other two: a scalar's hasheq, the steps and final mix of a
    /// collection hash, or `System/identityHashCode` (#1074, #1078).
    HashEq,
    /// `__cljn-process-control`: `System/exit` with the status of its second
    /// argument, or `Thread/sleep` for its second argument's milliseconds,
    /// as numbered by the first (#606).
    ProcessControl,
    /// `__cljn-multi-method`: the method of the multimethod whose ID is the
    /// first argument for the dispatch value of the second, or nil (#1002).
    MultiMethod,
    /// `__cljn-multi-dispatch-fn`: the dispatch function of the multimethod
    /// whose ID is the argument, or nil (#1347).
    MultiDispatchFn,
    /// `__cljn-multi-record!`: records the second argument as the function of
    /// the multimethod whose ID is the first; returns nil (#1347).
    MultiRecord,
    /// `__cljn-multi-id`: the ID of the multimethod whose recorded function is
    /// the argument, or nil (#1347).
    MultiId,
    /// `__cljn-not-fn-hook!`: installs the one-argument function that throws
    /// the exception of calling a value that is not a function; returns nil
    /// (#963).
    SetNotFnHook,
    /// `__cljn-no-method-hook!`: installs the two-argument function that throws
    /// the exception of a protocol method without an implementation for its
    /// receiver; returns nil (#1057).
    SetNoMethodHook,
    /// `__cljn-cast-hook!`: installs the two-argument function that throws
    /// the exception of using a value as an instance of a class it does not
    /// belong to, given the class name and the value; returns nil (#1062).
    SetCastHook,
    /// `__cljn-arity-hook!`: installs the two-argument function that throws
    /// `clojure.lang.ArityException`, given the argument count and the called
    /// function's name or the called keyword or collection; returns nil (#1064).
    SetArityHook,
    /// `__cljn-multi-isa-hook!`: installs the three-argument function that
    /// chooses, by `isa?`, the dispatch value of a multimethod call without
    /// an exact method, given the multimethod ID, the dispatch value and the
    /// vector of the method dispatch values; returns nil (#1272).
    SetMultiIsaHook,
    /// `__cljn-stack-overflow-hook!`: installs the function of no arguments
    /// that throws `java.lang.StackOverflowError` and arms the native stack
    /// guard; returns nil (#1100).
    SetStackOverflowHook,
    /// `__cljn-reader-class!`: makes the class name symbol its second argument
    /// the JVM class of the native reader its first argument, and returns the
    /// reader (#1085).
    SetReaderClass,
    /// `__cljn-capability`: the method that a `reify` registered for host
    /// object `x` under the core capability ID `id` (`-count`, `-deref`,
    /// `-meta`...), or nil (#1366).
    Capability,
}

impl QueryOp {
    /// The fixed number of arguments the operation takes.
    pub fn arity(self) -> usize {
        match self {
            QueryOp::GensymNext | QueryOp::RandomUuid => 0,
            QueryOp::FnP
            | QueryOp::SortedP
            | QueryOp::SetP
            | QueryOp::TypeKey
            | QueryOp::ClassCode
            | QueryOp::ZeroP
            | QueryOp::Seq
            | QueryOp::LazySeq
            | QueryOp::PersistentVectorP
            | QueryOp::UuidParse
            | QueryOp::VecMeta
            | QueryOp::ToBigDec
            | QueryOp::SortedComparator
            | QueryOp::BigDecInteger
            | QueryOp::LongOf
            | QueryOp::UncheckedLong
            | QueryOp::UncheckedInt
            | QueryOp::SetNotFnHook
            | QueryOp::SetNoMethodHook
            | QueryOp::SetCastHook
            | QueryOp::SetArityHook
            | QueryOp::SetMultiIsaHook
            | QueryOp::MultiDispatchFn
            | QueryOp::MultiId
            | QueryOp::SetStackOverflowHook => 1,
            QueryOp::Satisfies
            | QueryOp::LazyFilter
            | QueryOp::Identical
            | QueryOp::ClassIsa
            | QueryOp::MapEntry
            | QueryOp::VecWithMeta
            | QueryOp::BitAnd
            | QueryOp::LongFromHalves
            | QueryOp::IntegerToString
            | QueryOp::DoubleToInteger
            | QueryOp::MultiMethod
            | QueryOp::MultiRecord
            | QueryOp::RatioPart
            | QueryOp::SortedEmptyBy
            | QueryOp::SetReaderClass
            | QueryOp::Capability => 2,
            QueryOp::BigIntParse
            | QueryOp::PromotingArith
            | QueryOp::Math
            | QueryOp::HashEq
            | QueryOp::Subvec
            | QueryOp::LazyRange
            | QueryOp::ProcessControl
            | QueryOp::Bits => 3,
        }
    }
}
