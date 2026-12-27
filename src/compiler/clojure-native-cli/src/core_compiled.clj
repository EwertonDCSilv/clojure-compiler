;; Compiled portion of clojure.core, preloaded by every `clojure-native build`.
;;
;; This file uses only forms accepted by the native compiler. Functions are
;; intentionally eager unless their docstring states short-circuit behavior.
;; Differences from the JVM implementation are part of the current subset
;; contract rather than promises of future compatibility.

(ns clojure.core)

(defn pos?
  "Returns true when numeric `n` is greater than zero."
  [n] (> n 0))
(defn neg?
  "Returns true when numeric `n` is less than zero."
  [n] (< n 0))
;; `__cljn-class-code` and the numeric-tower primitives of ADR-0027 (runtime
;; fragments 25 to 27 and 105) are used before the main primitive declaration
;; below; the declaration only informs linters.
(declare __cljn-class-code __cljn-bigint-parse __cljn-integer-to-string
         __cljn-double-to-integer __cljn-promoting-arith __cljn-ratio-part
         __cljn-to-bigdec __cljn-bigdec-integer __cljn-zero? __cljn-seq
         __cljn-map-entry)
(defn __cljn-bigint?
  "Whether `x` is a clojure.lang.BigInt (ADR-0027), whose class code is 1021;
  backs `(instance? clojure.lang.BigInt x)`."
  [x]
  (= 1021 (__cljn-class-code x)))
(defn- big-integer-class?
  "Whether `x` is a clojure.lang.BigInt or a java.math.BigInteger (codes 1021, 1022)."
  [x]
  (let [k (__cljn-class-code x)]
    (or (= k 1021) (= k 1022))))
(defn ratio?
  "Returns true when `x` is a clojure.lang.Ratio (ADR-0027, #912), whose class
  code is 1023; backs `(instance? clojure.lang.Ratio x)`."
  [x]
  (= 1023 (__cljn-class-code x)))
(defn decimal?
  "Returns true when `x` is a java.math.BigDecimal (ADR-0027, #914), whose class
  code is 1024; backs `(instance? java.math.BigDecimal x)`."
  [x]
  (= 1024 (__cljn-class-code x)))
(defn zero?
  "Returns true when number `n` is zero: an integer equal to 0, the double 0.0
  or -0.0, or a BigDecimal of value zero at any scale (#914), as on the JVM; a
  Ratio never is. Eager. A non-number returns false, where the JVM throws
  ClassCastException."
  [n]
  (__cljn-zero? n))
(defn integer?
  "Returns true when `x` is an integer: a Long or Byte (`int?`), a
  clojure.lang.BigInt or a java.math.BigInteger (#911). A whole double is not
  an integer."
  [x]
  (or (int? x) (big-integer-class? x)))
(defn rational?
  "Returns true when `x` is a rational number: an integer (`integer?`), a
  Ratio (#912) or a BigDecimal (#914), as on the JVM."
  [x]
  (or (integer? x) (ratio? x) (decimal? x)))
(defn nat-int?
  "Returns true when `x` is a Long or Byte (`int?`) that is not negative; a
  BigInt is not, as on the JVM."
  [x]
  (and (int? x) (not (neg? x))))
(defn pos-int?
  "Returns true when `x` is a Long or Byte (`int?`) above zero."
  [x]
  (and (int? x) (pos? x)))
(defn neg-int?
  "Returns true when `x` is a Long or Byte (`int?`) below zero."
  [x]
  (and (int? x) (neg? x)))
(declare integer-argument-error)
(defn even?
  "Returns true when integer `n`, a fixnum, boxed Long, Byte or BigInt, is
  evenly divisible by two. Any other value, a double included, throws the
  JVM's IllegalArgumentException `Argument must be an integer: n` (#1062).
  A Long or Byte is tested first, by an inline tag check (#1370), so the
  common case calls neither `integer?` nor the BigInt test."
  [n]
  (if (int? n)
    (= (mod n 2) 0)
    (if (integer? n)
      (= (mod n 2) 0)
      (integer-argument-error n))))
(defn odd?
  "Returns true when integer `n`, a fixnum, boxed Long, Byte or BigInt, is not
  even. A non-integer throws as `even?` does. A Long or Byte is answered
  without calling `even?` (#1370); `(mod n 2)` is 0 or 1 for any sign."
  [n]
  (if (int? n)
    (= (mod n 2) 1)
    (not (even? n))))
(defn max
  "Returns the greatest of `x`, `y` and the eagerly reduced `more` arguments.

  The one- and two-argument arities allocate nothing (#470); `more` is folded
  pairwise. A call with two arguments compiles to an inline fixnum comparison
  (#471). As on the JVM, a NaN operand is returned and the chosen operand is
  not converted (`(max 3 2.5)` is 3); BigInts compare exactly with Longs and
  as their nearest double with doubles (#911)."
  ([x] x)
  ([x y] (max x y))
  ([x y & more] (reduce max (max x y) more)))
(defn- extreme-key
  "The item of `x`, `y` and `more` that `better?` prefers by the value of `k`:
  `(better? ky kx)` keeps `y` over `x`. Calls `k` once per item, eagerly."
  [better? k x y more]
  (let [kx (k x)
        ky (k y)
        later? (better? ky kx)]
    (loop [v (if later? y x)
           kv (if later? ky kx)
           more (seq more)]
      (if more
        (let [w (first more)
              kw (k w)]
          (if (better? kw kv)
            (recur w kw (next more))
            (recur v kv (next more))))
        v))))

(defn max-key
  "Returns the argument for which `(k x)`, a number, is greatest; on a tie the
  last such argument, as on the JVM 1.12. Eager; calls `k` once per argument."
  ([_k x] x)
  ([k x y] (if (> (k x) (k y)) x y))
  ([k x y & more] (extreme-key >= k x y more)))

(defn min-key
  "Returns the argument for which `(k x)`, a number, is least; on a tie the
  last such argument, as on the JVM 1.12. Eager."
  ([_k x] x)
  ([k x y] (if (< (k x) (k y)) x y))
  ([k x y & more] (extreme-key <= k x y more)))

(defn min
  "Returns the least of `x`, `y` and the eagerly reduced `more` arguments.

  The one- and two-argument arities allocate nothing (#470); `more` is folded
  pairwise. A call with two arguments compiles to an inline fixnum comparison
  (#471). As on the JVM, a NaN operand is returned and the chosen operand is
  not converted (`(min 1 2.5)` is 1); BigInts compare exactly with Longs and
  as their nearest double with doubles (#911)."
  ([x] x)
  ([x y] (min x y))
  ([x y & more] (reduce min (min x y) more)))
(defn rem
  "Returns the remainder of dividing integer `dividend` by integer `divisor`,
  truncated toward zero like `quot`, so its sign follows `dividend`. Eager.
  With a BigInt operand the result is a BigInt (ADR-0027). A divisor of -1
  gives zero of the operands' class, so `(rem Long/MIN_VALUE -1)` does not
  overflow. A zero divisor throws ArithmeticException \"Divide by zero\" when an
  operand is a BigInt; for two Longs it terminates with the `quot` diagnostic,
  where the JVM throws. The JVM also accepts doubles; here a non-integer
  terminates with the `quot` diagnostic."
  [dividend divisor]
  (if (= divisor -1)
    (* 0 dividend divisor)
    (- dividend (* (quot dividend divisor) divisor))))
(defn abs
  "Returns the absolute value of number `a`, as `Math/abs`: Long/MIN_VALUE
  returns itself, a BigInt its negation when negative, and a double a
  non-negative double (-0.0 gives 0.0, NaN stays NaN). Eager; a non-number
  terminates with the `<` diagnostic."
  [a]
  (cond
    (float? a) (if (<= a 0.0) (- 0.0 a) a)
    (and (int? a) (= a -9223372036854775808)) a
    (neg? a) (- a)
    :else a))

(defn- reduce-items
  "Folds `f` over the items of sequential `coll` from `acc`, honoring `reduced`."
  [f acc coll]
  (if (empty? coll)
    acc
    (let [next-acc (f acc (first coll))]
      (if (reduced? next-acc)
        (unreduced next-acc)
        (recur f next-acc (rest coll))))))

(defn- map-entries
  "Returns the map entries `[k v]` of map `m` as a vector, in its iteration
  order; each is a clojure.lang.MapEntry (#1116)."
  [m]
  (reduce-kv (fn [acc k v] (conj acc (__cljn-map-entry k v))) [] m))

(declare __cljn-host-object? __cljn-host-object-class __cljn-host-object-slot
         __cljn-persistent-vector? __cljn-host-object volatile! vreset! deref
         host-throwable host-unsupported)

(defn- reduce-vector
  "Folds `f` over persistent vector `v` from index `i` and `acc`, honoring
  `reduced`. Reads items with `nth`, so it allocates no seq of `v` (#484)."
  [f acc v i]
  (if (< i (count v))
    (let [next-acc (f acc (nth v i))]
      (if (reduced? next-acc)
        (unreduced next-acc)
        (recur f next-acc v (inc i))))
    acc))

(defn- reduce-init-object?
  "Whether `x` is a `(reify clojure.lang.IReduceInit ...)` object (#462): a host
  object whose slot 0 is its `reduce` method as a function of `[f init]`.

  The quoted class symbol is built on each evaluation, so `reduce` calls this
  only for host objects (see `reduce`)."
  [x]
  (= 'clojure.lang.IReduceInit (__cljn-host-object-class x)))

;; INVARIANT: nil until the embedded clojure.core.protocols loads; then the
;; map `{:coll-reduce f :kv-reduce g}` of its protocol functions, which
;; `reduce` and `reduce-kv` call for host objects only (#1133).
(def ^:private reduce-protocols
  "The reduction protocol functions of clojure.core.protocols, or nil."
  (atom nil))

(defn __cljn-install-reduce-protocols!
  "Internal: records the `{:coll-reduce f :kv-reduce g}` protocol functions
  that clojure.core.protocols calls this with when it loads (#1133), and
  returns nil."
  [fns]
  (reset! reduce-protocols fns)
  nil)

(defn- eduction-object?
  "Whether `x` is a `clojure.core.Eduction` made by `eduction` (#885): a host
  object of its transducer, its source collection and a thunk of its seq."
  [x]
  (= 'clojure.core.Eduction (__cljn-host-object-class x)))

(defn- iteration-object?
  "Whether x is the seqable, reducible host object produced by iteration."
  [x]
  (= 'clojure.core.Iteration (__cljn-host-object-class x)))

(declare eduction-reduce)

(defn- reduce-without-init
  "Throws `:unsupported-host-call` for `reduce` without an initial value of a
  host object of class `class-name` that only implements IReduceInit, where the JVM
  throws ClassCastException."
  [class-name]
  (throw (ex-info "reduce sem valor inicial: o objeto só implementa IReduceInit"
                  {:kind :unsupported-host-call :member "reduce" :type class-name})))

(defn- reduce-host-native
  "The native fold of host object `coll`: a reified IReduceInit through its
  method, which needs `acc`, an eduction through `transduce`, and an
  iteration through its step loop. Other host objects use their seq."
  ([f coll]
   (cond
     (reduce-init-object? coll) (reduce-without-init "clojure.lang.IReduceInit")
     (eduction-object? coll) (reduce-without-init "clojure.core.Eduction")
     (iteration-object? coll) (reduce-without-init "clojure.core.Iteration")
     (empty? coll) (f)
     :else (reduce-items f (first coll) (rest coll))))
  ([f acc coll]
   (cond
     (reduce-init-object? coll) ((__cljn-host-object-slot coll 0) f acc)
     (eduction-object? coll) (eduction-reduce f acc coll)
     (iteration-object? coll) ((__cljn-host-object-slot coll 0) f acc)
     :else (reduce-items f acc coll))))

(defn- reduce-host
  "The fold of host object `coll`: `coll-reduce` once clojure.core.protocols
  is loaded (#1133), so a deftype's own `CollReduce` method runs, else
  `reduce-host-native`."
  ([f coll]
   (if-let [protocols (deref reduce-protocols)]
     ((:coll-reduce protocols) coll f)
     (reduce-host-native f coll)))
  ([f acc coll]
   (if-let [protocols (deref reduce-protocols)]
     ((:coll-reduce protocols) coll f acc)
     (reduce-host-native f acc coll))))

(defn reduce
  "Eagerly folds `coll` from left to right, starting with `acc`.

  Without `acc`, the first item starts the fold, and an empty `coll` returns
  `(f)`, as on the JVM. A step returning `(reduced x)` stops the fold with `x`.
  A map folds over its `[k v]` entries, as on the JVM. A persistent vector, and
  the entry vector of a map, is folded by index without building a seq (#484). A
  reified
  `clojure.lang.IReduceInit` (#462) folds through its own `reduce` method, whose
  result is returned as is; it has no items, so reducing it without `acc` throws
  `:unsupported-host-call`, where the JVM fails to make a seq of it. Once
  clojure.core.protocols is loaded, a host object folds through `coll-reduce`
  (#1133); native collections never consult it."
  ;; Hot path: `reduce` runs once per call of many core functions, so the
  ;; dispatch stays in this body (each extra function layer costs more than a
  ;; short fold saves), and `__cljn-persistent-vector?`, `map?` and
  ;; `__cljn-host-object?` compile to type-byte tests that branch inline (#484).
  ([f coll]
   (cond
     (__cljn-persistent-vector? coll)
     (if (< 0 (count coll)) (reduce-vector f (nth coll 0) coll 1) (f))
     (map? coll)
     (let [entries (map-entries coll)]
       (if (< 0 (count entries)) (reduce-vector f (nth entries 0) entries 1) (f)))
     (__cljn-host-object? coll) (reduce-host f coll)
     (empty? coll) (f)
     :else (reduce-items f (first coll) (rest coll))))
  ([f acc coll]
   (cond
     (__cljn-persistent-vector? coll) (reduce-vector f acc coll 0)
     (map? coll) (reduce-vector f acc (map-entries coll) 0)
     (__cljn-host-object? coll) (reduce-host f acc coll)
     :else (reduce-items f acc coll))))

(defn __cljn-reduce-native
  "Internal: `reduce` without `coll-reduce`, the fold of the Object
  implementations of clojure.core.protocols (#1133)."
  ([f coll]
   (if (__cljn-host-object? coll) (reduce-host-native f coll) (reduce f coll)))
  ([f acc coll]
   (if (__cljn-host-object? coll) (reduce-host-native f acc coll) (reduce f acc coll))))

(defn reduced
  "Wraps `x` in a `clojure.lang.Reduced` value (#877) so that `reduce`,
  `reduce-kv` and transducers stop and return `x`; `@r` and `deref` return `x`.
  The value is a host object of that class, not a map or collection. Unlike the
  JVM, it prints as a native host object rather than `#object[...]`."
  [x]
  (__cljn-host-object 'clojure.lang.Reduced [x]))

(defn reduced?
  "Returns true when `x` is a `clojure.lang.Reduced` value made by `reduced`
  (#877). The host-object type test runs inline first, so the fold steps of
  `reduce` allocate nothing for other accumulators."
  [x]
  (and (__cljn-host-object? x) (= 'clojure.lang.Reduced (__cljn-host-object-class x))))

(defn ensure-reduced
  "Returns an already reduced value unchanged, or wraps `x` once with `reduced`
  (#807, #877)."
  [x]
  (if (reduced? x) x (reduced x)))

(defn unreduced
  "Returns the value wrapped by `reduced`, or `x` itself when it is not reduced."
  [x]
  (if (reduced? x) (__cljn-host-object-slot x 0) x))

(defn- map-xf
  "Returns the step function of the `(map f)` transducer over reducing fn `rf`."
  [f rf]
  (fn
    ([] (rf))
    ([result] (rf result))
    ([result input] (rf result (f input)))
    ([result input & inputs] (rf result (apply f input inputs)))))

(defn- seqs-of
  "Returns a vector of `(seq c)` for each collection in `colls`, or nil when
  any of them is empty."
  [colls]
  (let [ss (mapv seq colls)]
    (when (every? some? ss) ss)))

(defn- map-seqs
  "Returns a lazy seq of `(apply f firsts)` over the collections in vector
  `colls`, stopping at the shortest."
  [f colls]
  (lazy-seq
    (when-let [ss (seqs-of colls)]
      (cons (apply f (mapv first ss)) (map-seqs f (mapv rest ss))))))

(defn map
  "Returns a lazy seq of `(f item)` for each item in `coll` (ADR-0028 G4).

  Each item is computed when its cell is first realized and cached; unlike the
  JVM, no source is realized in chunks of 32, so side effects run one item at
  a time. Realizing one item costs bounded stack, so infinite and very long
  sources work. With several collections `f` receives one item of each and the
  result stops at the shortest collection. `(map f)` returns a transducer
  (#880) whose step applies `f` to the input, or to several inputs; init and
  completion pass through to the wrapped reducing function."
  ([f] (fn [rf] (map-xf f rf)))
  ([f coll]
   (lazy-seq
     (when-let [s (seq coll)]
       (cons (f (first s)) (map f (rest s))))))
  ([f c1 c2]
   (lazy-seq
     (let [s1 (seq c1) s2 (seq c2)]
       (when (and s1 s2)
         (cons (f (first s1) (first s2)) (map f (rest s1) (rest s2)))))))
  ([f c1 c2 & colls]
   (map-seqs f (into [c1 c2] colls))))

(declare __cljn-lazy-filter __cljn-lazy-new)

(defn filter
  "Returns a lazy seq of the items of `coll` for which `pred` is truthy.

  Realizing a cell calls `pred` on the items up to the next match, one at a
  time (the JVM realizes chunked sources 32 items at a time). `(filter pred)`
  returns a transducer (#880) that passes an input on only when `pred` is
  truthy for it; init and completion pass through."
  ([pred]
   (fn [rf]
     (fn
       ([] (rf))
       ([result] (rf result))
       ([result input] (if (pred input) (rf result input) result)))))
  ([pred coll]
   (__cljn-lazy-filter pred coll)))

(defn remove
  "Returns a lazy seq of the items in `coll` for which `pred` is falsey.

  Delegates to the lazy `filter` with the negated `pred`.
  `(remove pred)` returns the `filter` transducer of the negated `pred` (#881)."
  ([pred] (filter (fn [x] (not (pred x)))))
  ([pred coll]
   (filter (fn [x] (not (pred x))) coll)))

(defn reverse
  "Eagerly returns a list containing the items of `coll` in reverse order."
  [coll]
  (reduce (fn [acc x] (cons x acc)) (list) coll))

(defn- incremental-sequence?
  "Returns true for native LazySeq and Iterate objects without forcing them."
  [coll]
  (let [tag (__cljn-host-object-class coll)]
    (or (= 'clojure.lang.LazySeq tag) (= 'clojure.lang.Iterate tag))))

(defn- lazy-take
  "Returns a lazy prefix of at most n items without forcing an empty prefix."
  [n coll]
  (lazy-seq
    (when (pos? n)
      (when-let [items (seq coll)]
        (cons (first items) (lazy-take (dec n) (rest items)))))))

(defn- take-step
  "Passes `input` to `rf` while volatile count `left` is positive and returns
  `ensure-reduced` of the result once the count is exhausted."
  [rf left result input]
  (let [k (deref left)
        result (if (pos? k) (rf result input) result)]
    (vreset! left (dec k))
    (if (pos? (dec k)) result (ensure-reduced result))))

(defn take
  "Returns at most the first n items. LazySeq and Iterate retain delayed
  traversal, while existing eager collections return a realized list.
  A non-positive n returns an empty prefix. `(take n)` returns a stateful
  transducer (#881) that stops the reduction after n inputs; each application
  to a reducing function starts a new count."
  ([n]
   (fn [rf]
     (let [left (volatile! n)]
       (fn
         ([] (rf))
         ([result] (rf result))
         ([result input] (take-step rf left result input))))))
  ([n coll]
   (if (incremental-sequence? coll)
     (lazy-take n coll)
     (if (if (empty? coll) true (<= n 0))
       (list)
       (cons (first coll) (take (dec n) (rest coll)))))))


(defn repeat
  "`(repeat x)` returns the infinite seq of `x` (#415), a `clojure.lang.Repeat`
  that `first`, `rest`, `next`, `seq`, `take`, `interleave`, `map` and `zipmap`
  consume item by item; `count`, `str` and printing throw `{:kind
  :infinite-sequence}` where the JVM never returns. `(repeat n x)` eagerly
  returns a list of `n` copies of `x`, `n` truncated to a long as on the JVM
  (#1060); a count below 1 returns an empty list. The one-argument form needs
  no realization thunk."
  ([x] (__cljn-host-object 'clojure.lang.Repeat [x]))
  ([n x]
   ;; loop/recur builds the list from its end without consuming the native stack.
   (loop [i (long n)
          acc (list)]
     (if (pos? i)
       (recur (dec i) (cons x acc))
       acc))))

(defn- iterate-cell
  "Stores x and a pending Iterate tail that calls f only when its cell is read."
  [f x]
  (cons x (__cljn-host-object 'clojure.lang.Iterate
                              [(fn [] (iterate-cell f (f x)))])))

(defn iterate
  "Returns x, (f x), and successive applications of f as an infinite seq.
  Each successor is computed only when read and cached for repeated traversal.
  Native count and printing throw :infinite-sequence on the unbounded input."
  [f x]
  (__cljn-host-object 'clojure.lang.Iterate [nil (iterate-cell f x)]))

(defn repeatedly
  "Calls f without arguments as each item is requested. With n, returns at most
  n such items; a non-positive n calls f zero times. Results are memoized."
  ([f] (lazy-seq (iterate (fn [_] (f)) (f))))
  ([n f] (take n (repeatedly f))))

(defn- drop-step
  "Skips `input` while volatile count `left` is positive, then passes it to `rf`."
  [rf left result input]
  (let [k (deref left)]
    (vreset! left (dec k))
    (if (pos? k) result (rf result input))))

(defn drop
  "Traverses at most `n` items and returns the rest of `coll` as a seq, `()`
  when nothing remains (#1060).

  Non-positive `n` returns `coll` itself when it is a seq, and its seq
  otherwise. Traversal is eager, where the JVM returns a lazy seq; the
  returned tail may share structure with the input. `(drop n)` returns a
  stateful transducer (#881) that skips the first n inputs; each application to
  a reducing function starts a new count."
  ([n]
   (fn [rf]
     (let [left (volatile! n)]
       (fn
         ([] (rf))
         ([result] (rf result))
         ([result input] (drop-step rf left result input))))))
  ([n coll]
   (if (if (empty? coll) true (<= n 0))
     (if (seq? coll) coll (or (seq coll) ()))
     (recur (dec n) (rest coll)))))

(defn range
  "Without arguments, returns the non-negative integers incrementally from 0.
  The finite arities eagerly return items from start (inclusive, default 0)
  to end (exclusive) by step (default 1). A zero step throws :invalid-input."
  ([] (iterate inc 0))
  ([n]
   (loop [i 0 acc (list)]
     (if (< i n)
       (recur (inc i) (cons i acc))
       (reverse acc))))
  ([start end] (range start end 1))
  ([start end step]
   (when (zero? step)
     (throw (ex-info "range: passo zero gera sequência infinita" {:kind :invalid-input})))
   (loop [i start acc (list)]
     (if (if (pos? step) (< i end) (> i end))
       (recur (+ i step) (cons i acc))
       (reverse acc)))))

(defn- keep-meta
  "Returns `coll` with the metadata of `source`, or `coll` itself when
  `source` has none."
  [coll source]
  (if-let [m (meta source)] (with-meta coll m) coll))

;; INVARIANT: the analyzer proves this accumulator linear and non-escaping before
;; rewriting the loop to a structural transient (ADR-0009/ADR-0010).
(defn into
  "Eagerly conjoins every item from `from` into collection `to`, returning a
  collection with the metadata of `to`, as on the JVM.

  `(into)` is `[]` and `(into to)` is `to`. `(into to xform from)` conjoins
  the items of `from` transformed by transducer `xform`, completing it once.
  Uses transient mutation internally, but returns a persistent value."
  ([] [])
  ([to] to)
  ([to from]
   (keep-meta (persistent! (reduce (fn [acc x] (conj! acc x)) (transient to) from)) to))
  ([to xform from]
   (let [rf (xform (fn ([acc] acc) ([acc x] (conj! acc x))))]
     (keep-meta (persistent! (rf (reduce rf (transient to) from))) to))))

(defn completing
  "Returns a reducing function from two-argument `f` (#878): `([] (f))`,
  `([result] (cf result))` and `([result input] (f result input))`. The
  completion function `cf` defaults to `identity`. Eager; `transduce` calls the
  completion arity once."
  ([f] (completing f identity))
  ([f cf]
   (fn
     ([] (f))
     ([result] (cf result))
     ([result input] (f result input)))))

(defn transduce
  "Reduces `coll` with `(xform f)` from `init`, or from `(f)` without it, then
  returns the completion `((xform f) result)` (#879). Eager: `coll` is folded by
  `reduce`, so a step returning `reduced` stops early and the completion arity
  still runs exactly once. Each call applies `xform` afresh, so stateful
  transducers start with new state."
  ([xform f coll] (transduce xform f (f) coll))
  ([xform f init coll]
   (let [rf (xform f)]
     (rf (reduce rf init coll)))))

(defn mapv
  "Eagerly applies `f` to every item in `coll`, or to one item of each of several
  collections up to the shortest, and returns a persistent vector."
  ([f coll]
   (persistent! (reduce (fn [acc x] (conj! acc (f x))) (transient []) coll)))
  ([f c1 c2 & colls]
   (vec (apply map f c1 c2 colls))))

(defn subvec
  "Returns the items of vector `v` from `start` (inclusive) to `end` (exclusive,
  default `(count v)`) as a new vector.

  Eager: the range is copied, where the JVM shares structure with `v`. Throws an
  `ex-info` with `:kind :index-out-of-bounds` unless 0 <= start <= end <= count,
  where the JVM throws IndexOutOfBoundsException."
  ([v start] (subvec v start (count v)))
  ([v start end]
   (when (or (< start 0) (< end start) (< (count v) end))
     (throw (ex-info "subvec: índices fora dos limites"
                     {:kind :index-out-of-bounds :start start :end end})))
   (loop [i start acc (transient [])]
     (if (< i end)
       (recur (inc i) (conj! acc (nth v i)))
       (persistent! acc)))))

(defn- map-indexed-from
  "Returns a lazy seq of `(f i item)` for the items of `coll`, counting from `i`."
  [f i coll]
  (lazy-seq
    (when-let [s (seq coll)]
      (cons (f i (first s)) (map-indexed-from f (inc i) (rest s))))))

(defn map-indexed
  "Returns a lazy seq of `(f index item)` for the items of `coll`, with indices
  from 0.

  Items are realized one at a time, without chunking; nil or an empty collection
  yields an empty seq. Only the two-argument arity is provided (no transducer)."
  [f coll]
  (map-indexed-from f 0 coll))

(defn next
  "Returns the items of `coll` after the first as a seq, or nil when none remain.

  Unlike `rest`, it never returns an empty seq. Eager like the native seqs."
  [coll]
  (seq (rest coll)))

(defn- seq-of
  "Eagerly returns the items of finite `coll` as a realized list; an empty or nil
  `coll` gives `()`."
  [coll]
  (reverse (reverse coll)))

(defn dorun
  "Realizes the items of a lazy seq for their side effects and returns nil.

  With `n`, stops after realizing at most `n` + 1 items, as on the JVM. Iterates,
  so a long seq costs no stack; an infinite seq without `n` never returns."
  ([coll]
   (when-let [s (seq coll)]
     (recur (next s))))
  ([n coll]
   (when (and (seq coll) (pos? n))
     (recur (dec n) (next coll)))))

(defn doall
  "Realizes the items of a lazy seq, as `dorun`, and returns the seq itself.

  With `n`, realizes at most `n` + 1 items. Realized cells are cached, so the
  returned seq does not call the producing functions again."
  ([coll] (dorun coll) coll)
  ([n coll] (dorun n coll) coll))

(defn- keep-step
  "Passes the result of `(f input)` to `rf` unless it is nil."
  [f rf result input]
  (let [v (f input)]
    (if (nil? v) result (rf result v))))

(defn- keep-from
  "Returns the seq of `coll` at the first item whose `(f item)` is non-nil,
  paired with that result as `[s v]`, or nil. Iterates over skipped items."
  [f coll]
  (loop [s (seq coll)]
    (when s
      (let [v (f (first s))]
        (if (nil? v) (recur (next s)) [s v])))))

(defn keep
  "Returns a lazy seq of the non-nil results of `(f item)` for the items of `coll`.

  `f` is called one item at a time as cells are realized, without chunking;
  `false` results are kept. `(keep f)` returns a transducer (#881) that passes
  on the non-nil results of `f`."
  ([f]
   (fn [rf]
     (fn
       ([] (rf))
       ([result] (rf result))
       ([result input] (keep-step f rf result input)))))
  ([f coll]
   (lazy-seq
     (when-let [found (keep-from f coll)]
       (cons (nth found 1) (keep f (rest (nth found 0))))))))

(defn drop-last
  "Returns a lazy seq of the items of `coll` without the last `n` (default 1).

  Each cell is realized together with the item `n` places ahead, so infinite
  sources work; `n` of zero or less keeps every item."
  ([coll] (drop-last 1 coll))
  ([n coll] (map (fn [x _] x) coll (lazy-seq (drop n coll)))))

(defn butlast
  "Returns a seq of all items of `coll` but the last, or nil when `coll` has at most
  one item. Eager, as on the JVM."
  [coll]
  (loop [acc [] s (seq coll)]
    (if (next s)
      (recur (conj acc (first s)) (next s))
      (seq acc))))

(defn- skip-prefix
  "Returns the seq positioned at the first item that fails pred."
  [pred coll]
  (loop [s (seq coll)]
    (if (and s (pred (first s)))
      (recur (next s))
      s)))

(defn drop-while
  "Returns the suffix starting at the first item that fails pred.
  LazySeq and Iterate delay the search. Other collections are consumed eagerly."
  [pred coll]
  (if (incremental-sequence? coll)
    (lazy-seq (skip-prefix pred coll))
    (seq-of (skip-prefix pred coll))))

(defn- lazy-take-while
  "Realizes one matching item at a time and stops at the first falsey match."
  [pred coll]
  (lazy-seq
    (when-let [s (seq coll)]
      (let [item (first s)]
        (when (pred item)
          (cons item (lazy-take-while pred (rest s))))))))

(defn take-while
  "Returns the prefix for which pred is truthy. LazySeq and Iterate yield a
  delayed prefix, while other collections are consumed eagerly."
  [pred coll]
  (if (incremental-sequence? coll)
    (lazy-take-while pred coll)
    (loop [s (seq coll) acc []]
      (if (and s (pred (first s)))
        (recur (next s) (conj acc (first s)))
        (seq-of acc)))))

(defn- lazy-take-nth
  "Returns a lazy seq of every `n`th item of `coll`, starting with its first."
  [n coll]
  (lazy-seq
    (when-let [s (seq coll)]
      (cons (first s) (lazy-take-nth n (lazy-seq (drop n s)))))))

(defn take-nth
  "Returns a lazy seq of every `n`th item of `coll`, starting with its first
  item; nil or empty input yields `()`.

  Realizing the next cell drops `n` items with `drop`, so a fractional step
  counts as the next integer and a step below 1 repeats the first item
  forever, as on the JVM (#1060). A step that is not a number throws when the
  second cell is realized. Supports two arguments."
  [n coll]
  (lazy-take-nth n coll))

(defn split-with
  "Returns `[(take-while pred coll) (drop-while pred coll)]`. Eager (the JVM's
  halves are lazy); each half is a seq, `()` when empty."
  [pred coll]
  [(take-while pred coll) (drop-while pred coll)])

(defn- interleave-seqs
  "Returns a lazy seq of the first item of each collection in vector `colls`,
  then the second, and so on, stopping at the shortest."
  [colls]
  (lazy-seq
    (when-let [ss (seqs-of colls)]
      (reduce (fn [tail x] (cons x tail))
              (interleave-seqs (mapv rest ss))
              (reverse (mapv first ss))))))

(defn interleave
  "Returns a lazy seq of the first item of each collection, then the second,
  and so on, stopping at the shortest; `()` with no collections.

  Realizing a round realizes one item of every collection."
  ([] (list))
  ([c1] (lazy-seq c1))
  ([c1 c2]
   (lazy-seq
     (let [s1 (seq c1) s2 (seq c2)]
       (when (and s1 s2)
         (cons (first s1) (cons (first s2) (interleave (rest s1) (rest s2))))))))
  ([c1 c2 & colls]
   (interleave-seqs (into [c1 c2] colls))))

(defn- distinct-from
  "Returns a lazy seq of the items of `coll` absent from set `seen`, each once.
  Duplicates are skipped iteratively."
  [seen coll]
  (lazy-seq
    (loop [s (seq coll)]
      (when s
        (let [x (first s)]
          (if (contains? seen x)
            (recur (next s))
            (cons x (distinct-from (conj seen x) (rest s)))))))))

(defn distinct
  "Returns a lazy seq of the items of `coll` without duplicates, keeping first
  occurrences in order; no transducer arity.

  Realizing a cell reads items up to the next unseen one, so an infinite source
  with finitely many distinct items never yields past them, as on the JVM."
  [coll]
  (distinct-from #{} coll))

;; Sequence helpers of issue #998. The ones the JVM makes lazy (`cycle`,
;; `reductions`, `keep-indexed`, `partition-all`, `tree-seq`, `dedupe`) build
;; unchunked `lazy-seq` cells, so infinite sources work (ADR-0028 decision 5).

(defn ffirst
  "Returns the first item of the first item of `x`: `(first (first x))`; nil
  when either is missing."
  [x]
  (first (first x)))

(declare number? boolean?)

(defn- require-findable
  "Throws the JVM's IllegalArgumentException of `find` when `m` is a number,
  string, keyword, symbol, boolean or set, none of which is associative
  (#1063). Other receivers, such as maps, vectors, records and transients,
  pass."
  [m]
  (when (or (number? m) (string? m) (keyword? m) (symbol? m) (boolean? m) (set? m))
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "find not supported on type: " (class m)) nil nil))))

(defn find
  "Returns the map entry `[k v]` of key `k` in the map or vector `m`, a
  clojure.lang.MapEntry (#1116), or nil when `m` has no such key or is nil.
  An entry with a nil value is found. A scalar or set receiver throws the
  JVM's IllegalArgumentException (#1063)."
  [m k]
  (require-findable m)
  (when (and (some? m) (contains? m k))
    (__cljn-map-entry k (get m k))))

(defn- all-distinct?
  "Whether no item of `items` equals another, given the set `seen` of earlier
  items. Stops at the first repeat."
  [seen items]
  (loop [seen seen
         s (seq items)]
    (cond
      (nil? s) true
      (contains? seen (first s)) false
      :else (recur (conj seen (first s)) (next s)))))

(defn distinct?
  "Returns true when no two of the arguments are equal (`=`). One argument is
  always distinct; with more, stops at the first repeated value. Requires at
  least one argument."
  ([_x] true)
  ([x y] (not= x y))
  ([x y & more]
   (if (= x y) false (all-distinct? #{x y} more))))

(defn not-empty
  "Returns `coll` when it has items, else nil; nil and an empty string, map,
  set or seq give nil."
  [coll]
  (when (seq coll) coll))

(defn- cycle-from
  "The lazy cycle that continues at seq `s` and restarts at seq `all`."
  [s all]
  (lazy-seq
    (if s
      (cons (first s) (cycle-from (next s) all))
      (cycle-from all all))))

(defn cycle
  "Returns a lazy infinite seq repeating the items of `coll` in order; an empty
  or nil `coll` gives `()`. `coll` is traversed again on each repetition."
  [coll]
  (if-let [s (seq coll)]
    (cycle-from s s)
    ()))

(defn reductions
  "Returns a lazy seq of the intermediate values of `(reduce f init coll)`,
  starting with `init`. Without `init`, starts with the first item, or returns
  `(f)` alone for an empty `coll`. A `reduced` value ends the seq with its
  contents. Each value is computed when its cell is read."
  ([f coll]
   (lazy-seq
     (if-let [s (seq coll)]
       (reductions f (first s) (rest s))
       (list (f)))))
  ([f init coll]
   (if (reduced? init)
     (list (deref init))
     (cons init
           (lazy-seq
             (when-let [s (seq coll)]
               (reductions f (f init (first s)) (rest s))))))))

(defn- keep-indexed-from
  "The lazy seq of the non-nil `(f i item)` for the items of `coll`, indices
  starting at `i`."
  [f i coll]
  (lazy-seq
    (loop [i i
           s (seq coll)]
      (when s
        (let [v (f i (first s))]
          (if (nil? v)
            (recur (inc i) (next s))
            (cons v (keep-indexed-from f (inc i) (rest s)))))))))

(defn keep-indexed
  "Returns a lazy seq of the non-nil results of `(f index item)` for the items
  of `coll`, with indices from 0; `false` results are kept. Items are read one
  at a time, without chunking. No transducer arity."
  [f coll]
  (keep-indexed-from f 0 coll))

(defn partition-all
  "Returns a lazy seq of lists of `n` items of `coll`, each `step` items (default
  `n`) after the previous one; the last lists may hold fewer items. A nil or
  empty `coll` gives `()`. Each list is realized when its cell is read. No
  transducer arity; a non-positive `step` repeats the first list forever, as on
  the JVM."
  ([n coll] (partition-all n n coll))
  ([n step coll]
   (lazy-seq
     (when-let [s (seq coll)]
       (cons (doall (take n s)) (partition-all n step (nthrest s step)))))))

(defn nthrest
  "Returns the items of `coll` after its first `n`, as `rest` would after `n`
  calls: `()` once they run out, even for nil. A non-positive `n` returns `coll`
  itself. Traverses iteratively."
  [coll n]
  (if (pos? n)
    (loop [n n
           xs coll]
      (if (and (pos? n) (seq xs))
        (recur (dec n) (rest xs))
        (if (nil? xs) () xs)))
    coll))

(defn nthnext
  "Returns the seq of the items of `coll` after its first `n`, as `next` would
  after `n` calls, or nil once they run out. A non-positive `n` returns
  `(seq coll)`. Traverses iteratively."
  [coll n]
  (loop [n n
         xs (seq coll)]
    (if (and xs (pos? n))
      (recur (dec n) (next xs))
      xs)))

(defn nnext
  "Returns `(next (next coll))`: the seq after the first two items of `coll`,
  or nil when it has fewer than three (#1128)."
  [coll]
  (next (next coll)))

(defn split-at
  "Returns `[(take n coll) (drop n coll)]`, both as seqs: `[() (seq of coll)]`
  for a non-positive `n` and `[(items) ()]` past the end."
  [n coll]
  [(take n coll) (lazy-seq (drop n coll))])

(defn tree-seq
  "Returns a lazy seq of the nodes of the tree at `root`, depth first and
  parents before children: `(children node)` gives the children of each node
  for which `(branch? node)` is truthy. Nodes are visited as cells are read, so
  an infinite tree yields its first nodes."
  [branch? children root]
  (lazy-seq
    (cons root
          (when (branch? root)
            (mapcat (fn [node] (tree-seq branch? children node)) (children root))))))

(defn- dedupe-from
  "The lazy seq of the items of `coll` that differ from the item before them,
  where `prev` is a vector holding the item before `coll`, or empty."
  [prev coll]
  (lazy-seq
    (loop [s (seq coll)]
      (when s
        (let [x (first s)]
          (if (and (seq prev) (= x (nth prev 0)))
            (recur (next s))
            (cons x (dedupe-from [x] (rest s)))))))))

(defn- dedupe-step
  "Passes `input` to `rf` unless it equals the input before it, held in
  volatile `prev`."
  [rf prev result input]
  (let [before (deref prev)]
    (vreset! prev [input])
    (if (and (seq before) (= input (nth before 0)))
      result
      (rf result input))))

(defn dedupe
  "Returns a lazy seq of the items of `coll` without consecutive duplicates
  (`=`); nil or an empty `coll` gives `()`. `(dedupe)` returns a stateful
  transducer that does the same; each application to a reducing function starts
  afresh. The JVM's `(dedupe coll)` goes through `sequence`."
  ([]
   (fn [rf]
     (let [prev (volatile! [])]
       (fn
         ([] (rf))
         ([result] (rf result))
         ([result input] (dedupe-step rf prev result input))))))
  ([coll] (dedupe-from [] coll)))

(defn trampoline
  "Calls `f` with `args`, then keeps calling the result without arguments while
  it is a function, and returns the first value that is not one. Iterates, so
  mutual recursion through returned fns costs no stack; to return a fn, wrap
  it in a data structure."
  ([f]
   (let [r (f)]
     (if (fn? r) (recur r) r)))
  ([f & args]
   (trampoline (fn [] (apply f args)))))

(defn constantly
  "Returns a function that accepts any arguments and always returns `x`."
  [x]
  (fn [& _] x))

(defn- or-calls
  "`(or (f a) (f b) ...)` over `items`: the first truthy value, else the last
  value (nil without items). Short-circuits."
  [f items]
  (loop [s (seq items)
         v nil]
    (if s
      (let [r (f (first s))]
        (if r r (recur (next s) r)))
      v)))

(defn some-fn
  "Returns a function that returns the first truthy value of a predicate of
  `p`/`ps` applied to its arguments. Short-circuits. As on the JVM, the first
  three arguments are tried predicate by predicate; with at most three
  predicates the last falsey value is returned when nothing matches (nil with no
  arguments or more than three), and further arguments are tried argument by
  argument; with more predicates the result is then nil and further arguments
  are tried predicate by predicate."
  [p & ps]
  (let [preds (cons p ps)
        any-pred (fn [x] (some (fn [q] (q x)) preds))
        any-arg (fn [args] (fn [q] (some q args)))]
    (fn [& args]
      (let [head (take 3 args)
            tail (drop 3 args)
            found (if (< (count preds) 4)
                    (or-calls (fn [q] (or-calls q head)) preds)
                    (some (any-arg head) preds))]
        (cond
          (or found (empty? tail)) found
          (< (count preds) 4) (some any-pred tail)
          :else (some (any-arg tail) preds))))))

(defn every-pred
  "Returns a predicate that is true when every one of the given predicates is
  truthy for every argument, and true with no arguments. Short-circuits; the
  result is a boolean."
  [p & ps]
  (let [preds (cons p ps)]
    (fn [& xs] (every? (fn [x] (every? (fn [q] (q x)) preds)) xs))))

(defn number?
  "Returns true when `x` is a number: natively an integer (a Long or a Byte,
  #461, or a BigInt or BigInteger, #911), a Ratio (#912), a BigDecimal
  (#914) or a double."
  [x]
  (or (integer? x) (float? x) (ratio? x) (decimal? x)))

(def ^:private object-get-class-npe
  "The JVM's NullPointerException message of a numeric operation on nil."
  "Cannot invoke \"Object.getClass()\" because \"x\" is null")

(declare throw-cast-error)

(defn num
  "Returns number `x` unchanged, and nil for nil, as the JVM's cast to
  Number (#1271). Any other value throws ClassCastException."
  [x]
  (if (or (nil? x) (number? x))
    x
    (throw-cast-error "java.lang.Number" x)))

(defn ==
  "Compares adjacent numeric values. A single argument returns true. Integer
  pairs compare exactly; other pairs compare by value, exactly between
  integers, Ratios and BigDecimals (#912, #914) and as doubles when a double is
  involved, as on the JVM. Comparison stops at the first mismatch. A
  non-number reached by a comparison throws the JVM's ClassCastException, or
  NullPointerException for nil (#1062)."
  ([_] true)
  ([x y]
   (if (and (number? x) (number? y))
     (if (and (integer? x) (integer? y))
       (= x y)
       (and (<= x y) (<= y x)))
     (let [bad (if (number? x) y x)]
       (throw-cast-error (if (nil? bad) object-get-class-npe "java.lang.Number") bad))))
  ([x y & more]
   (if (== x y)
     (loop [previous y remaining more]
       (if (empty? remaining)
         true
         (let [current (first remaining)]
           (if (== previous current)
             (recur current (rest remaining))
             false))))
     false)))

(defn true?
  "Returns true when `x` is the value true."
  [x]
  (identical? x true))

(defn false?
  "Returns true when `x` is the value false."
  [x]
  (identical? x false))

(defn every?
  "Returns true when `pred` is truthy for every item in `coll`.

  Evaluation stops at the first falsey result."
  [pred coll]
  (cond
    (empty? coll) true
    (pred (first coll)) (recur pred (rest coll))
    :else false))

(defn some
  "Returns the first truthy value produced by `pred`, or nil.

  Evaluation stops at the first truthy result."
  [pred coll]
  (if (empty? coll)
    nil
    (let [r (pred (first coll))]
      (if r r (some pred (rest coll))))))

(defn not-any?
  "Returns true when `pred` is falsey for every item of `coll`, the negation
  of `some`; true for an empty `coll` (#1075). Stops at the first truthy
  result."
  [pred coll]
  (not (some pred coll)))

(defn not-every?
  "Returns true when `pred` is falsey for some item of `coll`, the negation of
  `every?`; false for an empty `coll` (#1269). Stops at the first falsey
  result."
  [pred coll]
  (not (every? pred coll)))

(defn any?
  "Returns true for any argument, nil and false included (#1075)."
  [_x]
  true)

(defn some?
  "Returns true when `x` is not nil; `false` is a value, so `(some? false)` is true."
  [x]
  (not (nil? x)))

;; `__cljn-str-sub`, `__cljn-gensym-next`, `__cljn-random-uuid`, `__cljn-uuid-parse` and `__cljn-sb-*` are internal
;; primitives (runtime fragments 95, 60, 81, 82, 97 and 98). Primitives resolve before vars
;; in call position; the declaration only informs linters.
(declare __cljn-bit-and __cljn-jvm __cljn-str-sub __cljn-str-index-of __cljn-gensym-next __cljn-random-uuid __cljn-math __cljn-hasheq __cljn-process-control __cljn-bits
         __cljn-uuid-parse __cljn-type-key
         __cljn-class-isa? __cljn-sorted-comparator __cljn-sorted-range
         __cljn-ref-new __cljn-ref-get __cljn-ref-put __cljn-ref-kind __cljn-capability
         __cljn-ref-meta __cljn-ref-set-meta! __cljn-ref-watches __cljn-ref-set-watches!
         __cljn-multi-id __cljn-multi-method __cljn-multi-dispatch-fn
         __cljn-sb-new __cljn-sb-append __cljn-sb-delete __cljn-sb-resize __cljn-sb-length __cljn-sb-capacity __cljn-sb?
         __cljn-host-object-set! __cljn-str-trim __cljn-str-lower __cljn-str-upper __cljn-str-replace
         __cljn-str-format-float
         getenv process-environment process-cwd __cljn-process-info
         bytes->vec bytes->string bytes-of-vec read-char-from
         file-exists? directory? file? file-size file-modified delete-file list-dir
         path-absolute path-normalize real-path)

;; Mutable references (issue #280): atoms (kind 0), volatiles (1) and delays,
;; pending (2, holding their thunk) or realized (3), over one runtime Ref type.
;; The runtime is single-threaded; there are no validators. Atoms keep a watch
;; map, nil until `add-watch` (#1129).

(defn atom
  "Returns an atom holding `x`. The `:meta` option sets its metadata map (#903);
  other options are ignored, as on the JVM, except `:validator`, which throws
  `ex-info` with `{:kind :unsupported}` because validators are not native
  (#536). Watches are added with `add-watch`."
  ([x] (__cljn-ref-new 0 x))
  ([x & options]
   (let [opts (apply hash-map options)
         a (__cljn-ref-new 0 x)]
     (when (contains? opts :validator)
       (throw (ex-info "atom: :validator não é suportado nativamente"
                       {:kind :unsupported :option :validator})))
     (__cljn-ref-set-meta! a (get opts :meta))
     a)))

(defn volatile!
  "Returns a volatile holding `x`."
  [x]
  (__cljn-ref-new 1 x))

(defn volatile?
  "Returns true when `x` is a volatile."
  [x]
  (= 1 (__cljn-ref-kind x)))

(defn __cljn-delay
  "Internal: returns a pending delay that will call `thunk` once; `delay` expands
  to it."
  [thunk]
  (__cljn-ref-new 2 thunk))

(defn delay?
  "Returns true when `x` is a delay, realized or not."
  [x]
  (let [kind (__cljn-ref-kind x)]
    (or (= kind 2) (= kind 3))))

(declare future-object? future-value)

(defn realized?
  "Returns true for a forced delay, LazySeq or Iterate cell, or a native future.
  Checks realization state without forcing its argument."
  [x]
  (or (= 3 (__cljn-ref-kind x))
      (future-object? x)
      (and (incremental-sequence? x)
           (nil? (__cljn-host-object-slot x 0)))))

(defn __cljn-pending?
  "Whether `x` is a clojure.lang.IPending, the `instance?` test of that class
  (#1351): a delay, a native future, or a LazySeq or Iterate cell."
  [x]
  (or (delay? x) (future-object? x) (incremental-sequence? x)))

(defn __cljn-host-isRealized-0
  "`(.isRealized p)`: whether IPending `p` is realized, as `realized?` (#1351)."
  [p]
  (realized? p))

(defn var?
  "Returns true when `x` is a Var object, as `(var x)` and `#'x` return (#366)."
  [x]
  (= 'clojure.lang.Var (__cljn-host-object-class x)))

(defn __cljn-atom-instance?
  "Whether `x` is a clojure.lang.Atom, the `instance?` test of that class
  (#1349); volatiles and delays are not."
  [x]
  (= 0 (__cljn-ref-kind x)))

(defn __cljn-ideref?
  "Whether `x` is a clojure.lang.IDeref, the `instance?` test of that class
  (#1349): an atom, volatile or delay, a Var, a `reduced` value or a native
  future. Unlike the JVM, promises are not IDerefs."
  [x]
  (or (not= -1 (__cljn-ref-kind x)) (var? x) (reduced? x) (future-object? x)))

(defn __cljn-iref?
  "Whether `x` implements JVM IRef: native Vars and atoms do."
  [x]
  (or (var? x) (__cljn-atom-instance? x)))

(defn __cljn-ireference?
  "Whether `x` implements JVM IReference: native Vars, atoms and Namespaces do."
  [x]
  (or (__cljn-iref? x) (= 'clojure.lang.Namespace (__cljn-host-object-class x))))

(defn __cljn-no-instance?
  "False for every `x`: the `instance?` test of a class without native
  instances, such as clojure.lang.PersistentStructMap, since struct maps are
  not native (#1349)."
  [_x]
  false)

(defn __cljn-uuid-literal
  "Returns a java.util.UUID host object whose slot 0 is `canonical`, the
  lower-case 8-4-4-4-12 hexadecimal text the reader produces from a `#uuid`
  literal (#91). The runtime compares, hashes and prints UUIDs by that text;
  unlike Clojure/JVM, the text is not validated here, because only the reader
  calls this function."
  [canonical]
  (__cljn-host-object 'java.util.UUID [canonical]))

(defn __cljn-host-UUID-randomUUID-0
  "`(UUID/randomUUID)`: a fresh java.util.UUID of version 4 and the IETF variant
  (#747), whose 122 random bits come from the operating system, as the JVM's
  SecureRandom draws them. Eager; terminates the process when the system cannot
  supply entropy, where the JVM would block or throw."
  []
  (__cljn-uuid-literal (__cljn-random-uuid)))

(defn __cljn-host-UUID-fromString-1
  "`(UUID/fromString text)`: the java.util.UUID that string `text` names (#896),
  read with the lenient JDK 21 grammar of `#uuid` literals, so case, short and
  `+`-signed groups are canonicalized. Eager. Invalid text throws the JVM's
  IllegalArgumentException (`UUID string too large`, `Invalid UUID string: ...`)
  or NumberFormatException (a bad group, with its index). A non-string throws
  `ex-info` `{:kind :unsupported-host-call}`, where the JVM throws
  NullPointerException or ClassCastException. Only ASCII hexadecimal digits are
  accepted. Resolved only under `build --emulated-jdk-classes`, the default."
  [text]
  (if (string? text)
    (let [parsed (__cljn-uuid-parse text)]
      (if (string? parsed)
        (__cljn-uuid-literal parsed)
        (throw (host-throwable (if (= 0 (nth parsed 0))
                                 'java.lang.IllegalArgumentException
                                 'java.lang.NumberFormatException)
                               (nth parsed 1) nil nil))))
    (host-unsupported "fromString" text)))

(defn- uuid-half
  "The 16 lower-case hexadecimal digits of the 64-bit two's complement of `x`."
  [x]
  (let [digits (__cljn-integer-to-string (if (neg? x) (+' x 18446744073709551616N) x) 16)]
    (str (apply str (repeat (- 16 (count digits)) "0")) digits)))

(defn __cljn-host-new-UUID-2
  "`(UUID. msb lsb)`: the java.util.UUID whose most and least significant 64
  bits are Longs `msb` and `lsb` (#1002). Eager. A non-integer half throws
  `:unsupported-host-call`. Resolved only under `build --emulated-jdk-classes`,
  the default."
  [msb lsb]
  (if (and (int? msb) (int? lsb))
    (let [high (uuid-half msb)
          low (uuid-half lsb)]
      (__cljn-uuid-literal (str (subs high 0 8) "-" (subs high 8 12) "-" (subs high 12)
                                "-" (subs low 0 4) "-" (subs low 4))))
    (host-unsupported "UUID." (if (int? msb) lsb msb))))

(defn uuid?
  "Returns true when `x` is a java.util.UUID, as a `#uuid` literal reads (#91)."
  [x]
  (= 'java.util.UUID (__cljn-host-object-class x)))

(defn uri?
  "Returns true when `x` is a java.net.URI (#1309), as `URI/create` or
  `(URI. s)` builds it; false for anything else, a string included."
  [x]
  (= 'java.net.URI (__cljn-host-object-class x)))

(defn __cljn-host-new-URI-1
  "`(URI. text)`: the java.net.URI of string `text` (#1309), whose `str` and
  `.toString` are `text`. Eager. The text is not parsed, so a malformed URI
  is accepted where the JVM throws URISyntaxException, and two URIs are `=`
  only when identical, where the JVM compares their components. A non-string
  throws `ex-info` `{:kind :unsupported-host-call}`."
  [text]
  (if (string? text)
    (__cljn-host-object 'java.net.URI [text])
    (host-unsupported "URI." text)))

(defn __cljn-host-URI-create-1
  "`(URI/create text)`: the java.net.URI of string `text`, as `(URI. text)`
  builds it (#1309); the JVM's IllegalArgumentException for a malformed URI
  is not thrown."
  [text]
  (__cljn-host-new-URI-1 text))

(defn deref
  "Returns the value of atom, volatile or delay `r`, forcing a pending delay once,
  the current value of Var `r`, including a `binding` of a dynamic Var, the
  value of future `r` (#432), which throws ExecutionException over what its body
  threw, the value a `reduced` wraps (#877), or what the `deref` method of a
  `reify` of `clojure.lang.IDeref` returns (#1366).

  Other values are fatal; there is no blocking deref with a timeout."
  [r]
  (cond
    (var? r) ((__cljn-host-object-slot r 1))
    (future-object? r) (future-value r)
    (reduced? r) (__cljn-host-object-slot r 0)
    (= 2 (__cljn-ref-kind r)) (__cljn-ref-put r 3 ((__cljn-ref-get r)))
    :else (let [method (__cljn-capability r -11)]
            (if method (method r) (__cljn-ref-get r)))))

(defn force
  "Returns the value of delay `x`, forcing it once, or `x` when it is not a delay."
  [x]
  (if (delay? x) (deref x) x))

(defn- notify-watches
  "Calls each watch of atom `a` as `(f key a old new)` and returns nil."
  [a old-value new-value]
  (reduce-kv (fn [_ k f] (f k a old-value new-value) nil) nil (__cljn-ref-watches a)))

(defn reset!
  "Sets atom `a` to `v`, calls its watches with the old and new values (#1129)
  and returns `v`. A watch's exception propagates after the store.

  Watches run in the order of the native watch map, insertion order for a
  few keys, where the JVM uses hash order."
  [a v]
  (if (nil? (__cljn-ref-watches a))
    (__cljn-ref-put a 0 v)
    (let [old (__cljn-ref-get a)]
      (__cljn-ref-put a 0 v)
      (notify-watches a old v)
      v)))

(defn reset-vals!
  "Sets atom `a` to `v` like `reset!` and returns `[old v]`."
  [a v]
  (let [old (deref a)]
    [old (reset! a v)]))

(defn vreset!
  "Sets volatile `v` to `x` and returns `x`."
  [v x]
  (__cljn-ref-put v 1 x))

(defn swap!
  "Sets atom `a` to `(apply f @a args)` and returns the new value. Single-threaded:
  `f` runs exactly once."
  ([a f] (reset! a (f (deref a))))
  ([a f x] (reset! a (f (deref a) x)))
  ([a f x y] (reset! a (f (deref a) x y)))
  ([a f x y & more] (reset! a (apply f (deref a) x y more))))

(defn swap-vals!
  "Sets atom `a` to `(apply f @a args)` like `swap!` and returns `[old new]`.
  Single-threaded: `f` runs exactly once."
  ([a f] (let [old (deref a)] [old (reset! a (f old))]))
  ([a f x] (let [old (deref a)] [old (reset! a (f old x))]))
  ([a f x & more] (let [old (deref a)] [old (reset! a (apply f old x more))])))

;; INVARIANT: `__cljn-var-tests` holds one entry per Var test, in definition
;; order: {:ns ns-symbol :name symbol :var var :test fn}, plus `:file` and
;; `:line` for a `deftest`. A redefined test replaces its entry in place.
(def __cljn-var-tests
  "Atom of the tests attached to Vars: the native stand-in for the `:test`
  metadata of a Var (#920). `clojure.test` uses it as its `registry`."
  (atom []))

(defn- same-var-test?
  "True when test entries `a` and `b` name the same Var."
  [a b]
  (and (= (:ns a) (:ns b)) (= (:name a) (:name b))))

(defn- upsert-var-test
  "Returns `entries` with `entry` replacing the entry of the same Var, or added."
  [entries entry]
  (if (some (fn [e] (same-var-test? e entry)) entries)
    (mapv (fn [e] (if (same-var-test? e entry) entry e)) entries)
    (conj entries entry)))

(defn __cljn-register-var-test!
  "Records the test `entry` (`:ns`, `:name`, `:var`, `:test`, optional `:file`
  and `:line`) and returns its Var. A `def` or `defn` whose name has `:test`
  metadata calls it (#1093), as does `clojure.test/deftest`. Native-only: the
  JVM keeps the test fn in the Var's metadata."
  [entry]
  (swap! __cljn-var-tests upsert-var-test entry)
  (:var entry))

(defn vswap!
  "Sets volatile `v` to `(apply f @v args)` and returns the new value."
  [v f & args]
  (vreset! v (apply f (deref v) args)))

(defn compare-and-set!
  "Sets atom `a` to `replacement` when its value equals `old` and returns whether
  it did.

  Compares with `=`, where the JVM compares identity."
  [a old replacement]
  (if (= (deref a) old)
    (do (reset! a replacement) true)
    false))

(defn- require-atom
  "Returns `r` when it is an atom; otherwise throws `ex-info` with
  `{:kind :unsupported}` naming the operation `op`."
  [op r]
  (if (= 0 (__cljn-ref-kind r))
    r
    (throw (ex-info (str op ": só atoms têm watches nativamente")
                    {:kind :unsupported :operation op}))))

(defn add-watch
  "Adds the watch function `f` to atom `r` under `watch-key`, replacing a watch of
  the same key, and returns `r`. `f` runs as `(f key r old new)` after every
  successful `reset!`, `swap!`, `swap-vals!`, `reset-vals!` and
  `compare-and-set!`, also when the value is unchanged (#1129).

  Only atoms: a Var, ref, agent or volatile throws `ex-info` with
  `{:kind :unsupported}`, where the JVM watches Vars, refs and agents too."
  [r watch-key f]
  (require-atom "add-watch" r)
  (__cljn-ref-set-watches! r (assoc (__cljn-ref-watches r) watch-key f))
  r)

(defn remove-watch
  "Removes the watch of `watch-key` from atom `r`, if any, and returns `r`. The
  watch map becomes nil again with its last key, so later updates of `r` skip
  the notification. A non-atom throws like `add-watch`."
  [r watch-key]
  (require-atom "remove-watch" r)
  (let [ws (dissoc (__cljn-ref-watches r) watch-key)]
    (__cljn-ref-set-watches! r (when (seq ws) ws))
    r))

(defn memoize
  "Returns a function that caches the results of `f` by argument list, eagerly."
  [f]
  (let [cache (atom {})]
    (fn [& args]
      (if (contains? (deref cache) args)
        (get (deref cache) args)
        (let [result (apply f args)]
          (swap! cache assoc args result)
          result)))))

(def ^:dynamic *print-length*
  "Maximum number of collection items the printer shows; nil (unlimited). The
  native printer does not consult it; it exists so code can bind it (#293)."
  nil)

(def ^:dynamic *print-level*
  "Maximum nesting depth the printer shows; nil (unlimited). The native printer
  does not consult it; it exists so code can bind it (#293)."
  nil)

(def ^:dynamic *print-readably*
  "Whether `pr` prints strings and characters readably; true at the root, as on
  the JVM. The native printer does not consult it: compiled `pr` always prints
  readably, where the JVM prints a falsy binding as `print` does. The Var exists
  so code such as fipp can read and bind it (#1350)."
  true)

(def ^:dynamic *print-dup*
  "Whether the printer writes values by `print-dup`; false at the root, as on
  the JVM. The native printer does not consult it; it exists so code can read
  and bind it (#1350)."
  false)

(def ^:dynamic *print-meta*
  "Whether the printer writes metadata before values; false at the root, as on
  the JVM. The native printer does not consult it; it exists so code can read
  and bind it (#1350)."
  false)

(def ^:dynamic *clojure-version*
  "The Clojure version this compiler follows, as the map of the JVM's
  Clojure 1.12.5: `{:major 1 :minor 12 :incremental 5 :qualifier nil}`
  (#1128)."
  {:major 1 :minor 12 :incremental 5 :qualifier nil})

(defn clojure-version
  "Returns `*clojure-version*` as a string, `\"1.12.5\"`: major, minor and the
  incremental and `-qualifier` parts when present, as on the JVM (#1128)."
  []
  (let [{:keys [major minor incremental qualifier]} *clojure-version*]
    (str major "." minor
         (when incremental (str "." incremental))
         (when qualifier (str "-" qualifier)))))

(def ^:dynamic *read-eval*
  "Whether the reader evaluates `#=` forms; true at the root, as on the JVM.
  The native runtime reader never evaluates: `read-string` and `read` reject
  `#=` with `{:kind :invalid-input}` whatever the binding. The Var exists so
  code can bind it (#990)."
  true)

(def ^:dynamic *assert*
  "Whether `assert` checks its expression; true at the root, as on the JVM
  (#1300). Like the JVM's compiler, the build reads no binding of it at run
  time, and compiled `assert` forms always check: the Var exists so code such
  as schema's `macros` can read and bind it."
  true)

(defn- group-digits
  "Returns decimal text `digits` with commas between groups of three digits."
  [digits]
  (if (= "-" (subs digits 0 1))
    (str "-" (group-digits (subs digits 1)))
    (loop [s digits out ""]
      (if (<= (count s) 3)
        (str s out)
        (recur (subs s 0 (- (count s) 3)) (str "," (subs s (- (count s) 3)) out))))))

(defn __cljn-byte?
  "Whether `x` is a native java.lang.Byte (#461), the immediate value that `byte`
  and `unchecked-byte` return; its class code 1019 matches cljn_type_key."
  [x]
  (= 1019 (__cljn-class-code x)))

(defn __cljn-long?
  "Whether `x` is a java.lang.Long: an integer that is not a Byte (#461)."
  [x]
  (and (int? x) (not (__cljn-byte? x))))

(defn- format-integer
  "Returns `arg` when it is an integer; otherwise throws `:invalid-input` naming
  directive `directive`."
  [directive arg]
  (if (integer? arg)
    arg
    (throw (ex-info (str "format: %" directive " requer um inteiro")
                    {:kind :invalid-input}))))

(defn- radix-digit-values
  "The digits, most significant first, of the `total-bits` two's complement of
  integer `v` in base 2^`digit-bits`, as the JVM formats a negative Byte (8 bits)
  or Long (64 bits) in hex or octal; the top digit keeps only the bits left.
  Uses floored `mod` and exact `quot`, so negative values shift arithmetically."
  [v total-bits digit-bits]
  (loop [v v remaining total-bits out (list)]
    (if (<= remaining 0)
      out
      (let [width (min digit-bits remaining)
            base (case width 1 2 2 4 3 8 16)
            digit (mod v base)]
        (recur (quot (- v digit) base) (- remaining width) (cons digit out))))))

(defn- radix-text
  "Text of integer `arg` in base 2^`digit-bits` (4 hex, 3 octal), lowercase and
  without leading zeros: a Byte in 8-bit and any other integer in 64-bit two's
  complement, as `java.util.Formatter` renders Byte and Long values (#461)."
  [directive arg digit-bits]
  (let [v (format-integer directive arg)
        digits (radix-digit-values v (if (__cljn-byte? v) 8 64) digit-bits)
        significant (or (seq (drop-while zero? digits)) [0])]
    (apply str (map (fn [d] (subs "0123456789abcdef" d (inc d))) significant))))

(defn- float-text
  "Text of `arg` for conversion `f` or `e` with `precision` fraction digits (6
  when nil), rounded half up over its shortest decimal digits as
  `java.util.Formatter` does (#649); throws `:invalid-input` unless `arg` is a
  double."
  [conversion precision arg]
  (if (float? arg)
    (__cljn-str-format-float conversion (if (nil? precision) 6 precision) arg)
    (throw (ex-info (str "format: %" conversion " requer um número de ponto flutuante")
                    {:kind :invalid-input}))))

(declare date-conversion-text)

(defn- format-arg
  "Returns the unpadded text of `arg` for conversion `conversion` (`s`, `d`, `x`,
  `X`, `o`, `f`, `e`, or `t`/`T` with a date suffix), with `d` comma-grouped when
  `grouped?` and `precision` fraction digits for `f` and `e`."
  [conversion grouped? precision arg]
  (case conversion
    ("f" "e") (float-text conversion precision arg)
    "s" (if (nil? arg) "null" (str arg))
    "d" (let [text (str (format-integer (if grouped? ",d" "d") arg))]
          (if grouped? (group-digits text) text))
    "x" (radix-text "x" arg 4)
    "X" (__cljn-str-upper (radix-text "X" arg 4))
    "o" (radix-text "o" arg 3)
    (if (contains? #{"t" "T"} (subs conversion 0 1))
      (date-conversion-text conversion arg)
      (throw (ex-info (str "format: diretiva não suportada %" conversion)
                      {:kind :invalid-input})))))

(defn- format-flag?
  "Whether flag character `flag` occurs in the flags text `flags`."
  [flags flag]
  (some? (__cljn-str-index-of flags flag 0)))

(defn- scan-chars
  "The index of the first character of `s` at or after `i` outside the string
  `allowed`."
  [s i allowed]
  (if (and (< i (count s)) (format-flag? allowed (subs s i (inc i))))
    (recur s (inc i) allowed)
    i))

(defn- decimal-value
  "The value of the decimal digit text `digits`."
  [digits]
  (reduce (fn [acc c] (+ (* acc 10) (- (int c) 48))) 0 digits))

(defn- precision-end
  "The index after the precision `.N` that starts at `i` in `fmt`, or `i` when
  there is none; a `.` without digits throws `:invalid-input`."
  [fmt i]
  (if (and (< i (count fmt)) (= "." (subs fmt i (inc i))))
    (let [end (scan-chars fmt (inc i) "0123456789")]
      (when (= end (inc i))
        (throw (ex-info "format: precisão sem dígitos" {:kind :invalid-input})))
      end)
    i))

(defn- argument-index
  "Returns `[index start]` for the directive at index `i` (a `%`) of `fmt`: the
  1-based explicit argument index of a leading `n$`, or nil, and the index where
  the flags start (#900)."
  [fmt i]
  (let [digits-end (scan-chars fmt (inc i) "0123456789")]
    (if (and (< (inc i) digits-end) (= "$" (subs fmt digits-end (min (inc digits-end) (count fmt)))))
      [(decimal-value (subs fmt (inc i) digits-end)) (inc digits-end)]
      [nil (inc i)])))

(defn- directive-at
  "Returns `[flags width precision conversion length index]` of the format
  directive at index `i` (a `%`) of `fmt`: the flags text over `-`, `0` and `,`,
  the width or nil, the precision after `.` or nil, the conversion (one
  character, or `t`/`T` and its suffix), the directive's length and the explicit
  argument index or nil."
  [fmt i]
  (let [[index start] (argument-index fmt i)
        flags-end (scan-chars fmt start "-0,")
        width-end (scan-chars fmt flags-end "0123456789")
        conv-at (precision-end fmt width-end)
        date? (contains? #{"t" "T"} (subs fmt conv-at (min (inc conv-at) (count fmt))))
        conv-end (+ conv-at (if date? 2 1))]
    (when (< (count fmt) conv-end)
      (throw (ex-info "format: diretiva incompleta no fim" {:kind :invalid-input})))
    [(subs fmt start flags-end)
     (when (< flags-end width-end) (decimal-value (subs fmt flags-end width-end)))
     (when (< width-end conv-at) (decimal-value (subs fmt (inc width-end) conv-at)))
     (subs fmt conv-at conv-end)
     (- conv-end i)
     index]))

(defn- check-flags
  "Throws `:invalid-input` when `flags` or a precision do not apply to
  `conversion`, as `java.util.Formatter` rejects them: `-` and `0` need a width,
  `0` a numeric conversion, `,` the `d` conversion, and a precision `f` or `e`."
  [flags width precision conversion]
  (let [fail (fn [] (throw (ex-info (str "format: flags inválidas %" flags conversion)
                                    {:kind :invalid-input})))]
    (when (and (nil? width) (or (format-flag? flags "-") (format-flag? flags "0"))) (fail))
    (when (and (format-flag? flags "0") (= "s" conversion)) (fail))
    (when (and (format-flag? flags ",") (not= "d" conversion)) (fail))
    (when (and (some? precision) (not (contains? #{"f" "e"} conversion))) (fail))))

(defn- pad-text
  "Pads `text` to `width` (nil for none): left-justified with spaces for flag `-`,
  with zeros after any sign for flag `0`, and right-justified with spaces
  otherwise."
  [text flags width]
  (let [gap (if width (- width (count text)) 0)
        fill (fn [c] (apply str (repeat gap c)))]
    (cond
      (<= gap 0) text
      (format-flag? flags "-") (str text (fill " "))
      (not (format-flag? flags "0")) (str (fill " ") text)
      (= "-" (subs text 0 1)) (str "-" (fill "0") (subs text 1))
      :else (str (fill "0") text))))

(defn- format-directive
  "The text of directive `[flags width precision conversion]` applied to `arg`."
  [[flags width precision conversion] arg]
  (check-flags flags width precision conversion)
  (pad-text (format-arg conversion (format-flag? flags ",") precision arg) flags width))

(defn format
  "Returns `fmt` with each directive replaced by the next argument. Directives are
  `%[flags][width][.precision]conversion` with conversions `s` (nil as `null`),
  `d`, `x`, `X`, `o`, `f`, `e`, `%` and `n`, and flags `-` (left-justify), `0`
  (zero-pad) and `,` (grouping, `d` only). `x`/`X`/`o` render a negative Byte in
  8-bit and any other negative integer in 64-bit two's complement, as the JVM
  formats Byte and Long values (#461). `f` and `e` take a double, with
  `precision` fraction digits (default 6), rounded half up over its shortest
  decimal digits as `java.util.Formatter` does (#649). `t`/`T` with the suffixes
  `F T L z Y m d H M S` format a Calendar in its zone, or a Date, Timestamp or
  epoch milliseconds in UTC, the native default zone (#900). An explicit
  argument index `n$` selects the nth argument without consuming one.

  Eager. Other conversions (`g`, `a`) and date suffixes, relative indexes (`<`),
  precision on other conversions and flags that do not apply throw `ex-info`
  with `:kind :invalid-input`.
  Grouping and the decimal point follow an English locale, where the JVM follows
  the default locale."
  [fmt & args]
  (loop [i 0 out "" remaining args]
    (let [at (__cljn-str-index-of fmt "%" i)]
      (if (nil? at)
        (str out (subs fmt i))
        (let [[flags width precision conversion length index] (directive-at fmt at)
              text (str out (subs fmt i at))]
          (case conversion
            "%" (recur (+ at length) (str text "%") remaining)
            "n" (recur (+ at length) (str text "\n") remaining)
            (recur (+ at length)
                   (str text (format-directive [flags width precision conversion]
                                               (if index (nth args (dec index)) (first remaining))))
                   (if index remaining (rest remaining)))))))))

(declare __cljn-sorted-empty-by)

(defn empty
  "Returns an empty collection of the same kind as `coll`, or nil for nil and
  non-collections. Sorted collections stay sorted by the same comparator
  (#1103). Vectors, maps (#962) and sets (#1101) keep the metadata of `coll`.
  A record gives nil, where the JVM throws UnsupportedOperationException."
  [coll]
  (cond
    (nil? coll) nil
    ;; A record is a map (#1231) but has no empty form.
    (record? coll) nil
    (map? coll) (with-meta (if (sorted? coll) (__cljn-sorted-empty-by coll nil) {}) (meta coll))
    (set? coll) (with-meta (if (sorted? coll) (__cljn-sorted-empty-by coll nil) #{}) (meta coll))
    (vector? coll) (with-meta [] (meta coll))
    (seq? coll) (list)
    :else nil))

(defn list?
  "Returns true when `x` is a native list. Realized cons seqs also count.
  Deferred sequence objects stay distinct from lists after forcing."
  [x]
  (and (seq? x) (not (incremental-sequence? x))))

(defn counted?
  "Returns true when `coll` counts its items in constant time, as a JVM
  `clojure.lang.Counted` does: vectors, maps (records included), sets and lists
  (#1347). nil, strings and lazy or deferred seqs are not. Unlike the JVM, a
  realized cons seq is a list here, so it is counted, while a `range` and the
  seq of a vector or map are not."
  [coll]
  (or (vector? coll) (map? coll) (set? coll) (list? coll)))

(defn bounded-count
  "Returns the count of `coll` when it is `counted?`, else the number of its
  first items up to `n`, realizing at most `n` of them (#1347). The
  differences of `counted?` from the JVM apply."
  [n coll]
  (if (counted? coll)
    (count coll)
    (loop [i 0 s (seq coll)]
      (if (and s (< i n)) (recur (inc i) (next s)) i))))

(declare __cljn-vec-meta __cljn-vec-with-meta __cljn-namespace)

(defn- var-meta
  "Returns the metadata derived from the qualified name of Var `v` (#1096):
  `:name`, its unqualified symbol, and `:ns`, the interned Namespace object,
  plus `:macro true` for the Var of a core macro (#1301).
  An anonymous `with-local-vars` Var has no name and gives nil."
  [v]
  (when-let [sym (__cljn-host-object-slot v 0)]
    (cond-> {:name (symbol (name sym)) :ns (__cljn-namespace (symbol (namespace sym)))}
      (= :macro (__cljn-host-object-slot v 2)) (assoc :macro true))))

(defn meta
  "Returns the metadata of a native persistent vector, of an array, hash or
  sorted map or record (#962), of a symbol (#987), of a non-empty list or cons
  cell (#978), of an atom (#903), of a named Var or of a reified object
  (#1366), or nil for other values.
  A Var's metadata holds only `:name` and `:ns` (#1096): the JVM's `:doc`,
  `:arglists`, `:file`, `:line` and the Var's own keys are absent (#920).
  Unlike the JVM, the empty list, lazy seqs, sets and functions have no
  metadata natively (#529)."
  [x]
  (cond
    (= 0 (__cljn-ref-kind x)) (__cljn-ref-meta x)
    (var? x) (var-meta x)
    :else (let [method (__cljn-capability x -15)]
            (if method (method x) (__cljn-vec-meta x)))))

(defn- metadata-reference
  "Returns atom `iref`, or throws as the JVM does for a value that is not a
  reference: ClassCastException, or `ex-info` `{:kind :unsupported}` for a Var,
  whose metadata is not native (#920)."
  [iref]
  (cond
    (= 0 (__cljn-ref-kind iref)) iref
    (var? iref) (throw (ex-info "metadata de Var não é suportada nativamente"
                                {:kind :unsupported :value iref}))
    :else (throw (host-throwable 'java.lang.ClassCastException
                                 (str "class " (class iref)
                                      " cannot be cast to class clojure.lang.IReference")
                                 nil nil))))

(defn agent-error
  "Returns the error of agent `a`. Agents are not native, so no value is one and
  every call throws as the JVM does for a value that is not an agent:
  NullPointerException for nil, ClassCastException otherwise. It exists so code
  such as fipp, which calls it after `(instance? clojure.lang.Agent x)`,
  compiles (#1350)."
  [a]
  (if (nil? a)
    (throw (host-throwable 'java.lang.NullPointerException
                           "Cannot invoke \"clojure.lang.Agent.getError()\" because \"a\" is null"
                           nil nil))
    (throw (host-throwable 'java.lang.ClassCastException
                           (str "class " (class a) " cannot be cast to class clojure.lang.Agent")
                           nil nil))))

(defn reset-meta!
  "Replaces the metadata of atom `iref` with map `m` and returns `m` (#903).
  Eager. A value that is not a reference throws ClassCastException; a Var
  throws `ex-info` with `{:kind :unsupported}` (#920)."
  [iref m]
  (__cljn-ref-set-meta! (metadata-reference iref) m))

(defn alter-meta!
  "Sets the metadata of atom `iref` to `(apply f (meta iref) args)` and returns
  it (#903). `f` runs once, since the runtime is single-threaded. Throws like
  `reset-meta!`."
  [iref f & args]
  (reset-meta! iref (apply f (meta (metadata-reference iref)) args)))

(defn- metadata-holder?
  "Whether `x` can carry metadata natively: a persistent vector, an array, hash
  or sorted map, a record (#962), a hash or sorted set (#1101), a symbol
  (#987), or a list or cons cell, the values of type key 1002 (#978)."
  [x]
  (or (__cljn-persistent-vector? x) (map? x) (set? x) (symbol? x)
      (= 1002 (__cljn-type-key x))))

(defn- seq-with-meta
  "Returns seq `x` as a cons cell carrying metadata `m`, over its first item
  and its unrealized rest; this realizes only the first item. An empty seq
  returns unchanged (#1101)."
  [x m]
  (if-let [s (seq x)]
    (__cljn-vec-with-meta (cons (first s) (rest s)) m)
    x))

(defn with-meta
  "Returns a persistent vector, map, set, record, symbol or seq equal to `x`
  with metadata `m`, sharing its elements; a record keeps its type (#962). A
  symbol with metadata is a copy that `=`, `hash` and printing treat as `x`
  (#987), and so is a list or cons cell, whose rest is shared (#978). A set of
  at most eight items becomes a hash set (#1101). A lazy seq, iterate or
  repeat realizes its first item and becomes a cons cell over its unrealized
  rest, where the JVM keeps a LazySeq. A reified object becomes a copy with
  the same methods (#1366). `m` must be a map or nil. Unlike the JVM, the
  empty list, an empty lazy seq and other values return unchanged, without
  metadata."
  [x m]
  (cond
    (not (or (nil? m) (map? m)))
    (throw (ex-info "with-meta exige um mapa ou nil" {:metadata m}))
    (metadata-holder? x) (__cljn-vec-with-meta x m)
    (seq? x) (seq-with-meta x m)
    :else (let [method (__cljn-capability x -16)]
            (if method (method x m) x))))

(defn vary-meta
  "Applies f to the metadata of persistent vector, map, set, record, symbol or
  seq `x` and args (#962, #987, #978, #1101). Returns `x` carrying the
  resulting map or nil, as `with-meta` builds it; the empty list returns
  unchanged. Other receiver types throw `ex-info`, where the JVM throws
  ClassCastException."
  [x f & args]
  (if (or (metadata-holder? x) (seq? x))
    (with-meta x (apply f (meta x) args))
    (throw (ex-info "vary-meta exige um vetor, mapa, set, record, símbolo ou seq" {:value x}))))

(defn record?
  "Returns true when `x` is a record instance created by `defrecord`."
  [x]
  (keyword? (__cljn-type-key x)))

(defn coll?
  "Returns true when `x` is a persistent collection: a map, vector, set, seq,
  list, record or queue (#902). Strings, nil and Java collections are not."
  [x]
  (or (map? x) (vector? x) (set? x) (seq? x)
      (= 'clojure.lang.PersistentQueue (__cljn-host-object-class x))))

(defn indexed?
  "Returns true when `coll` supports `nth` in constant time, as
  clojure.lang.Indexed: a vector, a subvector or a map entry (#1075)."
  [coll]
  (instance? clojure.lang.Indexed coll))

(defn associative?
  "Returns true when `coll` supports `assoc` by key, as clojure.lang.Associative:
  a map, sorted map, vector, map entry or record (#1075)."
  [coll]
  (or (instance? clojure.lang.Associative coll) (record? coll)))

(defn double?
  "Returns true when `x` is a Double. Native floating-point numbers are all
  doubles, so it agrees with `float?`; a BigDecimal is not a Double (#1075)."
  [x]
  (float? x))

(defn- builtin-type
  "Returns the JVM class name symbol for the built-in class code `k` of
  `__cljn-class-code`, or `java.lang.Object` for a type without one. Codes 1014
  to 1018 match CLASS_CODE_* in runtime/105_class_hierarchy.c (#417, #413),
  1019 is the Byte key of cljn_type_key (#461), 1021 to 1024 are its BigInt,
  BigInteger, Ratio and BigDecimal keys (ADR-0027), 1025 is
  CLASS_CODE_STRING_WRITER (#970), 1026 CLASS_CODE_CHARACTER (#1094), 1027
  the map entry key of cljn_type_key (#1116) and 1028 its Double key (#1260)."
  [k]
  (case k
    1000 'java.lang.Long
    1001 'java.lang.String
    1002 'clojure.lang.ISeq
    1003 'clojure.lang.IFn
    1004 'clojure.lang.Keyword
    1005 'clojure.lang.PersistentVector
    1006 'clojure.lang.PersistentArrayMap
    1007 'clojure.lang.PersistentHashSet
    1011 'java.lang.Boolean
    1012 'clojure.lang.Symbol
    1013 'java.lang.StringBuilder
    1014 'clojure.lang.PersistentHashMap
    1015 'clojure.lang.PersistentTreeMap
    1016 'clojure.lang.PersistentTreeSet
    1017 'java.io.ByteArrayInputStream
    1018 'java.io.ByteArrayOutputStream
    1019 'java.lang.Byte
    1021 'clojure.lang.BigInt
    1022 'java.math.BigInteger
    1023 'clojure.lang.Ratio
    1024 'java.math.BigDecimal
    1025 'java.io.StringWriter
    1026 'java.lang.Character
    1027 'clojure.lang.MapEntry
    1028 'java.lang.Double
    'java.lang.Object))

(defn type
  "Returns the type of `x`: for a record, the value its record name evaluates to, so
  `(= (type r) Name)` holds; nil for nil; otherwise a symbol naming the JVM class.

  Maps and sets name their concrete JVM classes (#417): `PersistentArrayMap` up
  to 8 entries and `PersistentHashMap` above, as the native representation
  promotes at the same size, `PersistentTreeMap`, `PersistentHashSet` and
  `PersistentTreeSet`. Native `:type` metadata is never consulted, and types are not classes: a record's type prints as `:Name`
  rather than `ns.Name`, lists and seqs report `clojure.lang.ISeq`, functions
  `clojure.lang.IFn` and subvectors and map entries
  `clojure.lang.PersistentVector`. Characters report `java.lang.Character`
  (#1094). Instances of registered host classes such as the Throwable family
  return their class name symbol (#325), and native arrays their JVM binary
  class name, such as `[J` and, for byte arrays, `[B` (#1355), where the JVM
  prints the class as `long/1`."
  [x]
  (let [k (__cljn-class-code x)]
    (cond
      (keyword? k) k
      (symbol? k) k
      (nil? x) nil
      (float? x) 'java.lang.Double
      (bytes? x) (symbol "[B")
      :else (builtin-type k))))

(defn class
  "Returns the class of `x` as a fully qualified class name symbol, nil for nil
  (#358). A class name written as a value, such as `String`, evaluates to the same
  symbol, so `(= String (class \"s\"))` holds. Native values have no classes: the
  result is the name `type` reports, so maps give `clojure.lang.PersistentArrayMap`
  or another concrete map class, seqs `clojure.lang.ISeq`, functions
  `clojure.lang.IFn`, and a record its name keyword rather than its JVM class.
  With `--jvm-interop`, a Java handle gives its Java class name symbol, the
  value an imported class name evaluates to (#604); `type` of a handle is
  unchanged."
  [x]
  (if (__cljn-jvm 5 x nil)
    (__cljn-jvm 1 x ["getClass"])
    (type x)))

;; `(instance? Class x)` with a literal class name is lowered by the analyzer
;; (type_names.rs, #321): records, java.lang and clojure.lang types and registered
;; host classes with their subclasses. These functions serve the rest.

(defn- linked-list?
  "Whether x is a native java.util.LinkedList, whose slot 0 holds its items."
  [x]
  (= 'java.util.LinkedList (__cljn-host-object-class x)))

(defn- seq-interface-instance?
  "Whether class name `c` is an interface that every JVM seq implements beyond
  `clojure.lang.ISeq`, the type native seqs report, and `x` is a seq: lists and
  lazy seqs are `java.util.List` (#417) and `clojure.lang.IObj`, hence
  `clojure.lang.IMeta` (#978)."
  [c x]
  (and (or (= c 'java.util.List) (= c 'clojure.lang.IObj) (= c 'clojure.lang.IMeta))
       (seq? x)))

(defn- record-interface?
  "Whether class name `c` is an interface that every JVM defrecord class
  implements (Clojure 1.12.5), so a record is an instance of it (#1231)."
  [c]
  (contains? #{'clojure.lang.Associative 'clojure.lang.Counted 'clojure.lang.IHashEq
               'clojure.lang.IKeywordLookup 'clojure.lang.ILookup 'clojure.lang.IMeta
               'clojure.lang.IObj 'clojure.lang.IPersistentCollection
               'clojure.lang.IPersistentMap 'clojure.lang.IRecord 'clojure.lang.Seqable
               'java.io.Serializable 'java.lang.Iterable 'java.util.Map}
             c))

(def ^:private reified-interface-capabilities
  "The core capability IDs whose presence makes a reified object an instance
  of each `clojure.lang` interface (#1366), as
  clojure-analyzer/src/core_interfaces.rs numbers them."
  {'clojure.lang.Counted [-5]
   'clojure.lang.ILookup [-6 -7]
   'clojure.lang.Indexed [-2 -3]
   'clojure.lang.Seqable [-8]
   'clojure.lang.IFn [-9 -10]
   'clojure.lang.IDeref [-11]
   'clojure.lang.IHashEq [-12]
   'clojure.lang.IMeta [-15]
   'clojure.lang.IObj [-16]})

(defn- reified-interface?
  "Returns true when `x` is a reified object (#1366) that implements the
  `clojure.lang` interface named by symbol `c`: one of its capabilities is
  registered for the object's class. Every reified object is an `IObj`."
  [c x]
  (boolean (some (fn [id] (__cljn-capability x id)) (get reified-interface-capabilities c))))

(defn instance?
  "Returns true when `x` is an instance of `c`, for a class only known at run time
  (a local or an expression) or a class of the native value hierarchy (#417):
  `c` is `(type x)` (a record's name evaluates to its type) or, for a class name
  symbol, one of its JVM superclasses or interfaces, so
  `(instance? java.util.Map {})` holds. Registered host classes match only
  exactly or as `java.lang.Object` here, with native LinkedList and seq values
  also matching java.util.List, and seqs `clojure.lang.IObj` and
  `clojure.lang.IMeta` (#978). A record is an instance of the interfaces every
  JVM record implements, such as `java.util.Map` and `clojure.lang.Associative`
  (#1231). A reified object is an instance of the `clojure.lang` interfaces it
  implements (#1366). A class written literally with a predicate, as in
  `(instance? String x)`, is resolved by the compiler instead."
  [c x]
  (let [t (type x)]
    (or (= c t)
        (seq-interface-instance? c x)
        (and (= c 'java.util.List) (linked-list? x))
        (and (record? x) (record-interface? c))
        (and (= t 'clojure.core.Iteration)
             (or (= c 'clojure.lang.Seqable) (= c 'clojure.lang.IReduceInit)))
        (__cljn-class-isa? t c)
        (reified-interface? c x))))

(defn __cljn-instance-map?
  "Returns true when `x` is a `clojure.lang.IPersistentMap` on the JVM: a map or
  a record, as `map?` (#1231). Backs `(instance? IPersistentMap x)`."
  [x]
  (map? x))

;; -- Host classes (ADR-0021, #323) ----------------------------------------
;; Each registered instance method has one function `__cljn-host-<method>-<arity>`
;; (the receiver not counted), which the analyzer calls for `(.method target ...)`
;; and which dispatches on the receiver's runtime type; constructors are
;; `__cljn-host-new-<Class>-<arity>`. `java.lang.String` and
;; `java.lang.StringBuilder` (#324) are registered here; the Throwable family follows
;; (#325). Errors are `ex-info` values where the JVM throws exceptions of specific
;; classes, so `catch` of those classes does not select them.

(defn- host-unsupported
  "Throws the error of host member `member` called on `x`, whose type lacks it:
  `ex-info` with `{:kind :unsupported-host-call :member member :type t}`, where the
  JVM throws IllegalArgumentException."
  [member x]
  (let [t (str (type x))]
    (throw (ex-info (str "No matching method " member " found for class " t)
                    {:kind :unsupported-host-call :member member :type t}))))

(defn- host-out-of-bounds
  "Throws the error of String index `detail` out of range for `length` units:
  `ex-info` with `{:kind :index-out-of-bounds}`, where the JVM throws
  StringIndexOutOfBoundsException."
  [detail length]
  (throw (ex-info (str detail ", length " length)
                  {:kind :index-out-of-bounds :length length})))

(declare file-object? file-length file-last-name)

(defn __cljn-deftype-field
  "Internal: reads a public field of a compiled deftype with an explicit
  receiver hint. Throws :unsupported-host-call on a mismatched class."
  [receiver class-name index]
  (if (= class-name (__cljn-host-object-class receiver))
    (nth (__cljn-host-object-slot receiver 0) index)
    (host-unsupported "campo de deftype" receiver)))

(defn __cljn-host-length-0
  "`(.length s)`: the length of string or StringBuilder `s` in UTF-16 units, or
  the size in bytes of File `s` (#431). Other receivers throw
  `:unsupported-host-call`."
  [s]
  (cond
    (string? s) (count s)
    (__cljn-sb? s) (__cljn-sb-length s)
    (file-object? s) (file-length s)
    :else (host-unsupported "length" s)))

(defn __cljn-host-charAt-1
  "`(.charAt s i)`: UTF-16 unit `i` of string `s` as a char, a surrogate half for a
  character outside the BMP. An index out of range throws `:index-out-of-bounds`;
  other receivers throw `:unsupported-host-call`."
  [s i]
  (cond
    (not (string? s)) (host-unsupported "charAt" s)
    (and (>= i 0) (< i (count s))) (nth s i)
    :else (host-out-of-bounds (str "Index " i " out of bounds") (count s))))

(defn- host-substring
  "Returns UTF-16 units `begin` to `end` of string `s` for `.substring`, or throws
  `:index-out-of-bounds` for a range the JVM rejects."
  [s begin end]
  (if (and (<= 0 begin) (<= begin end) (<= end (count s)))
    (subs s begin end)
    (host-out-of-bounds (str "begin " begin ", end " end) (count s))))

(defn __cljn-host-trim-0
  "Removes UTF-16 code units through U+0020 from both ends of a String. Returns
  the same receiver if nothing is removed."
  [s]
  (if (string? s)
    (__cljn-str-trim s 7)
    (host-unsupported "trim" s)))

(defn __cljn-host-substring-1
  "`(.substring s begin)`: UTF-16 units `begin` to the end of string `s`. A bad
  index throws `:index-out-of-bounds`; other receivers `:unsupported-host-call`."
  [s begin]
  (if (string? s) (host-substring s begin (count s)) (host-unsupported "substring" s)))

(defn __cljn-host-substring-2
  "`(.substring s begin end)`: UTF-16 units `begin` (inclusive) to `end` (exclusive)
  of string `s`; a bound may split a character outside the BMP. A bad range throws
  `:index-out-of-bounds`; other receivers `:unsupported-host-call`."
  [s begin end]
  (if (string? s) (host-substring s begin end) (host-unsupported "substring" s)))

(defn __cljn-host-subSequence-2
  "`(.subSequence s begin end)` of a String or StringBuilder `s`: its UTF-16
  units `begin` (inclusive) to `end` (exclusive) as a new string, as
  `.substring` (#1294). A bad range throws `:index-out-of-bounds`; other
  receivers `:unsupported-host-call`."
  [s begin end]
  (cond
    (string? s) (host-substring s begin end)
    (__cljn-sb? s) (host-substring (str s) begin end)
    :else (host-unsupported "subSequence" s)))

(defn __cljn-host-contains-1
  "`(.contains s sub)`: whether string `sub` occurs in string `s`; the empty
  string occurs in every string. A non-string `sub` throws
  `:unsupported-host-call`, where the JVM accepts any CharSequence (#453)."
  [s sub]
  (if (and (string? s) (string? sub))
    (some? (__cljn-str-index-of s sub 0))
    (host-unsupported "contains" s)))

(defn- code-point-text
  "The string of code point `cp`, a surrogate pair above U+FFFF, or nil outside
  0..U+10FFFF."
  [cp]
  (cond
    (and (<= 0 cp) (<= cp 65535)) (str (char cp))
    (and (<= 65536 cp) (<= cp 1114111))
    (let [v (- cp 65536)]
      (str (char (+ 55296 (quot v 1024))) (char (+ 56320 (mod v 1024)))))))

(defn __cljn-host-indexOf-2
  "`(.indexOf s sub from)`: the UTF-16 index of `sub` in string `s` at or after
  `from` (clamped to `[0, length]`), or -1. `sub` is a string or an integer code
  point, as `String.indexOf(int)` (ring.util.codec passes `(int \\=)`, #453); a
  code point outside Unicode is never found. Any other `sub` throws
  `:unsupported-host-call`, as the JVM's reflective call does for a char."
  [s sub from]
  (let [target (if (integer? sub) (code-point-text sub) sub)]
    (cond
      (not (and (string? s) (or (string? sub) (integer? sub)))) (host-unsupported "indexOf" s)
      (nil? target) -1
      :else (let [at (__cljn-str-index-of s target from)] (if (nil? at) -1 at)))))

(defn __cljn-host-indexOf-1
  "`(.indexOf s sub)`: the UTF-16 index of string or code point `sub` in string
  `s`, or -1; see `__cljn-host-indexOf-2`."
  [s sub]
  (__cljn-host-indexOf-2 s sub 0))

(defn __cljn-host-lastIndexOf-2
  "`(.lastIndexOf s sub from)`: the last UTF-16 index of string `sub` in string
  `s` at or before `from` (capped at the last possible start), or -1; an empty
  `sub` is found at the cap. Scans backward comparing units, O(length * length of
  `sub`). A non-string `sub` throws `:unsupported-host-call`, as the JVM's
  reflective call does for a char."
  [s sub from]
  (if (and (string? s) (string? sub))
    (let [width (count sub)]
      ;; loop/recur scans backward without consuming the native stack.
      (loop [i (min from (- (count s) width))]
        (cond
          (neg? i) -1
          (= sub (subs s i (+ i width))) i
          :else (recur (dec i)))))
    (host-unsupported "lastIndexOf" s)))

(defn __cljn-host-lastIndexOf-1
  "`(.lastIndexOf s sub)`: the last UTF-16 index of string `sub` in string `s`, or
  -1; see `__cljn-host-lastIndexOf-2`."
  [s sub]
  (__cljn-host-lastIndexOf-2 s sub (count s)))

(defn- region-in-bounds?
  "Whether `length` units from `offset` fit in string `s`, a negative `length`
  counting as an empty region, as String.regionMatches checks its offsets."
  [s offset length]
  (and (not (neg? offset)) (<= offset (- (count s) length))))

(defn __cljn-host-regionMatches-4
  "`(.regionMatches s offset other other-offset length)`: whether `length` UTF-16
  units of string `s` from `offset` equal those of string `other` from
  `other-offset`. An offset out of range is false; a non-positive `length` with
  valid offsets is true. Five parameters mirror the JVM method and its receiver.
  Other receivers throw `:unsupported-host-call`."
  [s offset other other-offset length]
  (cond
    (not (and (string? s) (string? other))) (host-unsupported "regionMatches" s)
    (not (and (region-in-bounds? s offset length)
              (region-in-bounds? other other-offset length))) false
    (<= length 0) true
    :else (= (subs s offset (+ offset length))
             (subs other other-offset (+ other-offset length)))))

(defn __cljn-host-startsWith-2
  "`(.startsWith s prefix offset)`: whether string `s` has string `prefix` at
  UTF-16 unit `offset`; an offset out of range is false and an empty `prefix` at
  a valid offset is true, as on the JVM. A non-string `s` or `prefix`, or a
  non-integer `offset`, throws `:unsupported-host-call` where the JVM throws
  NullPointerException or ClassCastException."
  [s prefix offset]
  (if (and (string? s) (string? prefix) (int? offset))
    (__cljn-host-regionMatches-4 s offset prefix 0 (count prefix))
    (host-unsupported "startsWith" s)))

(defn __cljn-host-startsWith-1
  "`(.startsWith s prefix)`: whether string `s` begins with string `prefix`; see
  `__cljn-host-startsWith-2`."
  [s prefix]
  (__cljn-host-startsWith-2 s prefix 0))

(defn __cljn-host-endsWith-1
  "`(.endsWith s suffix)`: whether string `s` ends with string `suffix`, comparing
  UTF-16 units; see `__cljn-host-startsWith-2` for the failure behavior."
  [s suffix]
  (if (and (string? s) (string? suffix))
    (__cljn-host-startsWith-2 s suffix (- (count s) (count suffix)))
    (host-unsupported "endsWith" s)))

;; String members of the Ring codec, request and response helpers (#434). Case
;; mapping and case-insensitive comparison are ASCII-only, as the compiled
;; clojure.string: the JVM also maps non-ASCII letters.

(declare re-pattern __cljn-regex-replace)

(defn __cljn-host-replace-2
  "`(.replace s target replacement)`: string `s` with every non-overlapping
  `target` replaced by `replacement`, both chars or both strings, left to right.
  An empty target inserts `replacement` before every unit and at the end; for
  non-ASCII text the native unit is a byte, where the JVM's is a UTF-16 unit.
  Other argument types throw `:unsupported-host-call`, where the JVM throws
  IllegalArgumentException or NullPointerException."
  [s target replacement]
  (cond
    (not (string? s)) (host-unsupported "replace" s)
    (and (char? target) (char? replacement))
    (__cljn-str-replace s (str target) (str replacement))
    (and (string? target) (string? replacement))
    (__cljn-str-replace s target replacement)
    :else (host-unsupported "replace" target)))

(defn __cljn-host-replaceAll-2
  "`(.replaceAll s regex replacement)`: string `s` with every match of the
  pattern text `regex` replaced by the Java replacement string `replacement`
  (`$n` names group n, a backslash quotes the next character). Eager. An invalid
  pattern throws PatternSyntaxException as `re-pattern`; non-string arguments
  throw `:unsupported-host-call`."
  [s regex replacement]
  (if (and (string? s) (string? regex) (string? replacement))
    (__cljn-regex-replace s (re-pattern regex) replacement false)
    (host-unsupported "replaceAll" s)))

(defn __cljn-host-toLowerCase-0
  "`(.toLowerCase s)`: string `s` with ASCII letters in lower case. Other
  receivers throw `:unsupported-host-call`."
  [s]
  (if (string? s) (__cljn-str-lower s) (host-unsupported "toLowerCase" s)))

(defn __cljn-host-toUpperCase-0
  "`(.toUpperCase s)`: string `s` with ASCII letters in upper case. Other
  receivers throw `:unsupported-host-call`."
  [s]
  (if (string? s) (__cljn-str-upper s) (host-unsupported "toUpperCase" s)))

(defn __cljn-host-equalsIgnoreCase-1
  "`(.equalsIgnoreCase s other)`: whether strings `s` and `other` are equal
  ignoring ASCII case; a non-string `other`, such as nil, is false, as on the JVM.
  A non-string receiver throws `:unsupported-host-call`."
  [s other]
  (cond
    (not (string? s)) (host-unsupported "equalsIgnoreCase" s)
    (not (string? other)) false
    :else (= (__cljn-str-lower s) (__cljn-str-lower other))))

(def ^:private compiler-char-map
  "The munged name text of each character that is not valid in a JVM name, as
  Clojure 1.12.5's `Compiler/CHAR_MAP`."
  {\- "_", \: "_COLON_", \+ "_PLUS_", \> "_GT_", \< "_LT_", \= "_EQ_",
   \~ "_TILDE_", \! "_BANG_", \@ "_CIRCA_", \# "_SHARP_", \' "_SINGLEQUOTE_",
   \" "_DOUBLEQUOTE_", \% "_PERCENT_", \^ "_CARET_", \& "_AMPERSAND_",
   \* "_STAR_", \| "_BAR_", \{ "_LBRACE_", \} "_RBRACE_", \[ "_LBRACK_",
   \] "_RBRACK_", \/ "_SLASH_", \\ "_BSLASH_", \? "_QMARK_"})

(defn __cljn-host-Compiler-CHAR_MAP
  "`Compiler/CHAR_MAP`: the map from characters to the munged name text of
  Clojure 1.12.5 (#360), with the same 24 entries; its iteration order differs
  from the JVM's hash map."
  []
  compiler-char-map)

(defn- demunge-names
  "Each munged name of `compiler-char-map`, plus `$` for `/`, paired with the
  text it stands for and ordered longest first (#1310). Built on each call, so
  a program that never demunges initializes nothing (#1277)."
  []
  (sort-by (comp - count first)
           (cons ["$" "/"] (map (fn [[c munged]] [munged (str c)]) compiler-char-map))))

(defn- demunge-step
  "The `[text-of-match length]` of the first of the `demunge-names` pairs
  `names` whose munged name `s` holds at index `i`, or nil when none starts
  there."
  [names s i]
  (some (fn [[munged plain]]
          (when (= munged (subs s i (min (count s) (+ i (count munged)))))
            [plain (count munged)]))
        names))

(defn __cljn-host-Compiler-demunge-1
  "`(Compiler/demunge s)`: string `s` with each munged name of
  `Compiler/CHAR_MAP` replaced by its character and each `$` by `/`, left to
  right with the longest name first at each position, as Clojure 1.12.5's
  `Compiler.demunge` replaces `DEMUNGE_PATTERN` matches (#1310): `_` becomes
  `-` and `_QMARK_` becomes `?`. Eager; a non-string `s` throws as `subs`
  does."
  [s]
  (let [names (demunge-names)]
    (loop [i 0 out (transient [])]
      (if (>= i (count s))
        (apply str (persistent! out))
        (if-let [[plain n] (demunge-step names s i)]
          (recur (+ i n) (conj! out plain))
          (recur (inc i) (conj! out (subs s i (inc i)))))))))

(defn __cljn-host-Compiler-specials
  "`Compiler/specials`: the map from the 24 special form symbols of Clojure
  1.12.5 to nil (#1269), built on each read, so a program that never reads it
  initializes nothing (#1277). The JVM maps each to its parser object, and `&`
  to nil; as there, only the keys are meant to be read."
  []
  (zipmap '[& . case* catch clojure.core/import* def deftype* do finally fn* if
            let* letfn* loop* monitor-enter monitor-exit new quote recur reify*
            set! throw try var]
          (repeat nil)))

;; `javax.xml.stream.XMLStreamConstants` (#1270): the StAX event type codes,
;; Integers on the JVM and Longs here, which data.xml's `static-case` reads.

(defn __cljn-host-XMLStreamConstants-START_ELEMENT
  "`XMLStreamConstants/START_ELEMENT`, 1."
  []
  1)

(defn __cljn-host-XMLStreamConstants-END_ELEMENT
  "`XMLStreamConstants/END_ELEMENT`, 2."
  []
  2)

(defn __cljn-host-XMLStreamConstants-PROCESSING_INSTRUCTION
  "`XMLStreamConstants/PROCESSING_INSTRUCTION`, 3."
  []
  3)

(defn __cljn-host-XMLStreamConstants-CHARACTERS
  "`XMLStreamConstants/CHARACTERS`, 4."
  []
  4)

(defn __cljn-host-XMLStreamConstants-COMMENT
  "`XMLStreamConstants/COMMENT`, 5."
  []
  5)

(defn __cljn-host-XMLStreamConstants-SPACE
  "`XMLStreamConstants/SPACE`, 6."
  []
  6)

(defn __cljn-host-XMLStreamConstants-START_DOCUMENT
  "`XMLStreamConstants/START_DOCUMENT`, 7."
  []
  7)

(defn __cljn-host-XMLStreamConstants-END_DOCUMENT
  "`XMLStreamConstants/END_DOCUMENT`, 8."
  []
  8)

(defn __cljn-host-XMLStreamConstants-ENTITY_REFERENCE
  "`XMLStreamConstants/ENTITY_REFERENCE`, 9."
  []
  9)

(defn __cljn-host-XMLStreamConstants-ATTRIBUTE
  "`XMLStreamConstants/ATTRIBUTE`, 10."
  []
  10)

(defn __cljn-host-XMLStreamConstants-DTD
  "`XMLStreamConstants/DTD`, 11."
  []
  11)

(defn __cljn-host-XMLStreamConstants-CDATA
  "`XMLStreamConstants/CDATA`, 12."
  []
  12)

(defn __cljn-host-XMLStreamConstants-NAMESPACE
  "`XMLStreamConstants/NAMESPACE`, 13."
  []
  13)

(defn __cljn-host-XMLStreamConstants-NOTATION_DECLARATION
  "`XMLStreamConstants/NOTATION_DECLARATION`, 14."
  []
  14)

(defn __cljn-host-XMLStreamConstants-ENTITY_DECLARATION
  "`XMLStreamConstants/ENTITY_DECLARATION`, 15."
  []
  15)

(defn __cljn-check-record-string
  "Returns a valid Object.toString override result, including nil.
  Other results throw ExceptionInfo where the JVM casts to String."
  [value]
  (if (or (nil? value) (string? value))
    value
    (throw (ex-info "Object.toString deve retornar string ou nil" {:kind :invalid-return}))))

(defn __cljn-host-toString-0
  "`(.toString x)`: the text of any non-nil `x`, which is `(str x)`: a string
  returns its own text and a StringBuilder a fresh string with its content. A nil
  receiver throws `:unsupported-host-call`, where the JVM throws
  NullPointerException."
  [x]
  (if (nil? x) (host-unsupported "toString" x) (str x)))

(defn- host-negative-size
  "Throws the error of negative StringBuilder capacity `n`: `ex-info` with
  `{:kind :negative-array-size}`, where the JVM throws NegativeArraySizeException."
  [n]
  (throw (ex-info (str n) {:kind :negative-array-size :size n})))

(defn __cljn-host-new-StringBuilder-0
  "`(StringBuilder.)`: a new empty mutable builder of capacity 16. Its content is
  native WTF-8 text whose lengths count UTF-16 units."
  []
  (__cljn-sb-new 16))

(defn __cljn-host-new-StringBuilder-1
  "`(StringBuilder. x)`: for an integer `x`, an empty builder of capacity `x`
  (negative throws `:negative-array-size`); for a string or builder, one holding its
  text with capacity 16 plus its length. Capacity is bookkeeping only and allocates
  nothing up front. Other arguments throw `:unsupported-host-call`."
  [x]
  (cond
    (string? x) (__cljn-sb-append (__cljn-sb-new (+ 16 (count x))) x)
    (__cljn-sb? x) (__cljn-host-new-StringBuilder-1 (str x))
    (not (integer? x)) (host-unsupported "StringBuilder." x)
    (neg? x) (host-negative-size x)
    :else (__cljn-sb-new x)))

(declare writer-append!)

(defn __cljn-host-append-1
  "`(.append sb x)`: appends the text of `x` to StringBuilder `sb` and returns
  `sb`, mutated in place. The text is `(str x)`, except nil appends \"null\" as
  on the JVM; a high surrogate ending the content joins a low surrogate starting
  the text. Grows capacity to max(needed, 2 * old + 2). Amortized O(text). On a
  java.io.Writer, see `writer-append!` (#1080). Other receivers throw
  `:unsupported-host-call`."
  [sb x]
  (if (__cljn-sb? sb)
    (__cljn-sb-append sb (if (nil? x) "null" (str x)))
    (writer-append! sb x)))

(declare byte-buffer?)

(defn __cljn-host-capacity-0
  "`(.capacity x)`: the logical capacity of StringBuilder `x` under the JVM
  growth rule, or the size of java.nio.ByteBuffer `x` (#422). Other receivers
  throw `:unsupported-host-call`."
  [x]
  (cond
    (__cljn-sb? x) (__cljn-sb-capacity x)
    (byte-buffer? x) (count (__cljn-host-object-slot x 0))
    :else (host-unsupported "capacity" x)))

;; -- Throwable family and StackTraceElement (ADR-0021 slice 3, #325) -------
;; Instances are native host objects: a class name symbol and slots read with
;; `__cljn-host-object-slot`. Throwable slots are [message cause data] (data only
;; for ExceptionInfo); StackTraceElement slots are [class method file line].
;; `(Class. args)` of a Throwable class calls `__cljn-host-new-throwable-<n>` with
;; the class symbol first. `catch` selects among these classes by hierarchy.

(defn- throwable-class?
  "Whether class name symbol `c` names a registered Throwable class. Keep in sync
  with the Throwable family of clojure-analyzer/src/host_classes.rs and its
  java_io, java_nio, java_util and emulated_jdk modules."
  [c]
  (contains? '#{java.lang.Throwable java.lang.Exception java.lang.RuntimeException
                java.lang.Error java.lang.ThreadDeath java.lang.LinkageError
                java.lang.ExceptionInInitializerError
                java.lang.IncompatibleClassChangeError java.lang.IllegalAccessError
                java.lang.VirtualMachineError java.lang.StackOverflowError
                java.lang.IllegalArgumentException clojure.lang.ArityException
                java.lang.IllegalStateException
                java.lang.ClassCastException java.lang.UnsupportedOperationException
                java.lang.ArithmeticException clojure.lang.ExceptionInfo
                java.lang.NumberFormatException java.lang.ReflectiveOperationException
                java.lang.ClassNotFoundException java.util.regex.PatternSyntaxException
                java.lang.IndexOutOfBoundsException java.io.IOException
                java.io.EOFException java.io.FileNotFoundException
                java.util.concurrent.ExecutionException
                java.lang.ArrayIndexOutOfBoundsException java.lang.StringIndexOutOfBoundsException
                java.lang.ArrayStoreException java.lang.NegativeArraySizeException
                java.lang.NullPointerException java.lang.InterruptedException
                java.io.UnsupportedEncodingException
                java.nio.charset.UnsupportedCharsetException java.util.NoSuchElementException
                java.nio.file.FileSystemException java.nio.file.NoSuchFileException}
             c))

(defn- throwable?
  "Whether `x` is a native Throwable instance; values thrown directly (data maps,
  keywords) are not."
  [x]
  (throwable-class? (__cljn-host-object-class x)))

(defn- host-throwable
  "Returns a new instance of Throwable class symbol `cls` with `message`, `cause`
  and `data` (non-nil only for ExceptionInfo)."
  [cls message cause data]
  (__cljn-host-object cls [message cause data]))

(defn __cljn-extend-fn
  "The function of method keyword `k` in the method map `impls` that a
  run-time `extend` gave the type of receiver `x` (#1274), or a throw of the
  JVM's IllegalArgumentException `No implementation of method: k of protocol:
  #'pname found for class: C` when the map lacks it. Compiled-code helper."
  [impls k pname x]
  (or (get impls k)
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "No implementation of method: " k " of protocol: #'"
                                  pname " found for class: " (class x))
                             nil nil))))

(defn- builder-edit-index
  "Checks builder receiver and int argument, then returns its UTF-16 index or
  length. Deletion requires an existing unit, resizing accepts any nonnegative
  length. Invalid bounds throw StringIndexOutOfBoundsException."
  [member builder value deleting?]
  (if-not (__cljn-sb? builder)
    (host-unsupported member builder)
    (let [index (int value)
          length (__cljn-sb-length builder)]
      (when (or (neg? index) (and deleting? (>= index length)))
        (throw (host-throwable 'java.lang.StringIndexOutOfBoundsException
                               (if deleting?
                                 (str "index " index ", length " length)
                                 (str "String index out of range: " index))
                               nil nil)))
      index)))

(defn __cljn-host-deleteCharAt-1
  "Removes one UTF-16 unit and returns the same StringBuilder."
  [builder index]
  (__cljn-sb-delete builder (builder-edit-index "deleteCharAt" builder index true)))

(defn __cljn-host-setLength-1
  "Changes the StringBuilder length in UTF-16 units, padding with NUL on growth.
  Returns nil."
  [builder length]
  (__cljn-sb-resize builder (builder-edit-index "setLength" builder length false)))

(defn special-symbol?
  "Returns true for a special symbol of the Clojure 1.12.5 compiler. The test
  does not depend on whether the native compiler implements the special form."
  [x]
  (contains? '#{& . case* catch def deftype* do finally fn* if let* letfn* loop*
                monitor-enter monitor-exit new quote recur reify* set! throw try
                var clojure.core/import*}
             x))

(defn reader-conditional
  "Returns a ReaderConditional carrying form and a Boolean splice flag.
  Lookup exposes :form and :splicing?, and printing uses #? or #?@."
  [form splicing?]
  (__cljn-host-object 'clojure.lang.ReaderConditional [form (boolean splicing?)]))

(defn reader-conditional?
  "Returns true when x is a reader-conditional value."
  [x]
  (= 'clojure.lang.ReaderConditional (__cljn-host-object-class x)))

(defn- bit-operand
  "Returns integer `x`, or throws the JVM's IllegalArgumentException for a
  non-integer operand of a bit operation."
  [x]
  (if (int? x)
    x
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "bit operation not supported for: class " (class x))
                           nil nil))))

(defn bit-and
  "Returns the two's-complement bitwise AND of integers `x`, `y` and `more`
  (#859), eagerly, left to right, over the full 64-bit Long range (ADR-0026,
  #890). Bytes widen to Longs. A non-integer operand, such as a double or a
  BigInt, throws IllegalArgumentException `bit operation not supported for:
  class ...`, as on the JVM."
  ([x y] (__cljn-bit-and (bit-operand x) (bit-operand y)))
  ([x y & more] (reduce bit-and (bit-and x y) more)))

(defn- bit-op
  "Applies `__cljn-bits` operation `op` to the validated integers `x` and `y`."
  [op x y]
  (__cljn-bits op (bit-operand x) (bit-operand y)))

(defn bit-or
  "Returns the two's-complement bitwise OR of integers `x`, `y` and `more`,
  eagerly, left to right, as 64-bit Longs (#890). Bytes widen to Longs; a
  non-integer operand throws IllegalArgumentException, as `bit-and` does."
  ([x y] (bit-op 1 x y))
  ([x y & more] (reduce bit-or (bit-or x y) more)))

(defn bit-xor
  "Returns the two's-complement bitwise exclusive OR of integers `x`, `y` and
  `more`, eagerly, left to right, as 64-bit Longs (#890). Bytes widen to
  Longs; a non-integer operand throws IllegalArgumentException."
  ([x y] (bit-op 2 x y))
  ([x y & more] (reduce bit-xor (bit-xor x y) more)))

(defn bit-and-not
  "Returns `x` with the bits of `y` and of each of `more` cleared, the
  two's-complement `(bit-and x (bit-not y))`, eagerly, left to right, as
  64-bit Longs (#890). A non-integer operand throws IllegalArgumentException."
  ([x y] (bit-op 3 x y))
  ([x y & more] (reduce bit-and-not (bit-and-not x y) more)))

(defn bit-not
  "Returns the two's-complement bitwise complement of integer `x`, a 64-bit
  Long (#890). A non-integer throws IllegalArgumentException."
  [x]
  (__cljn-bits 4 (bit-operand x) 0))

(defn- wrapping-or
  "Applies wrapping `__cljn-bits` operation `op` (16 add, 17 subtract, 18
  multiply) to Longs or Bytes `x` and `y`, or calls `checked`, the arithmetic of
  the operands' class, for any other operand."
  [op checked x y]
  (if (and (int? x) (int? y))
    (__cljn-bits op x y)
    (checked x y)))

(defn unchecked-add
  "Returns `x` plus `y`. Two Longs wrap around 64 bits instead of throwing
  (#1076), so `(unchecked-add Long/MAX_VALUE 1)` is Long/MIN_VALUE; other
  numbers add as `+` does and a non-number throws its ClassCastException."
  [x y]
  (wrapping-or 16 + x y))

(defn unchecked-subtract
  "Returns `x` minus `y`, wrapping around 64 bits for two Longs (#1076);
  otherwise as `-`."
  [x y]
  (wrapping-or 17 - x y))

(defn unchecked-multiply
  "Returns `x` times `y`, wrapping around 64 bits for two Longs (#1076);
  otherwise as `*`."
  [x y]
  (wrapping-or 18 * x y))

(defn unchecked-inc
  "Returns `x` plus one, wrapping Long/MAX_VALUE to Long/MIN_VALUE (#1076);
  otherwise as `inc`."
  [x]
  (unchecked-add x 1))

(defn unchecked-inc-int
  "Returns `x` coerced with `int` plus one, wrapping Integer/MAX_VALUE to
  Integer/MIN_VALUE, as the step of `areduce` (#1251). Like `int`, it throws
  ArithmeticException `integer overflow` for a value beyond the int range
  and truncates a double. The result is a Long; the JVM returns an Integer."
  [x]
  (let [i (int x)]
    (if (== i 2147483647) -2147483648 (+ i 1))))

;; The 32-bit unchecked operations (#1271). Each coerces its arguments with
;; `int`, so a value beyond the int range throws ArithmeticException `integer
;; overflow` and a double truncates, as on the JVM, then wraps the exact result
;; to 32 bits. Results are Longs; the JVM returns Integers.

(declare arithmetic-error)

(defn- wrap-int
  "Returns integer `x` wrapped to the 32-bit two's complement range."
  [x]
  (let [low (bit-and x 4294967295)]
    (if (> low 2147483647) (- low 4294967296) low)))

(defn unchecked-add-int
  "Returns `x` plus `y` as ints, wrapping around 32 bits (#1271)."
  [x y]
  (wrap-int (+ (int x) (int y))))

(defn unchecked-subtract-int
  "Returns `x` minus `y` as ints, wrapping around 32 bits (#1271)."
  [x y]
  (wrap-int (- (int x) (int y))))

(defn unchecked-multiply-int
  "Returns `x` times `y` as ints, wrapping around 32 bits (#1271). The exact
  product of two ints fits in a Long."
  [x y]
  (wrap-int (* (int x) (int y))))

(defn unchecked-negate-int
  "Returns the negation of `x` as an int; Integer/MIN_VALUE is its own
  negation (#1271)."
  [x]
  (wrap-int (- (int x))))

(defn unchecked-dec-int
  "Returns `x` minus one as an int, wrapping Integer/MIN_VALUE to
  Integer/MAX_VALUE (#1271)."
  [x]
  (wrap-int (- (int x) 1)))

(defn unchecked-divide-int
  "Returns the quotient of `x` by `y` as ints, truncated toward zero;
  Integer/MIN_VALUE divided by -1 wraps to itself (#1271). A zero `y` throws
  ArithmeticException `/ by zero`."
  [x y]
  (let [d (int y)]
    (if (zero? d)
      (arithmetic-error "/ by zero")
      (wrap-int (quot (int x) d)))))

(defn unchecked-remainder-int
  "Returns the remainder of `x` by `y` as ints, with the sign of `x` (#1271).
  A zero `y` throws ArithmeticException `/ by zero`."
  [x y]
  (let [d (int y)]
    (if (zero? d)
      (arithmetic-error "/ by zero")
      (rem (int x) d))))

(defn unchecked-dec
  "Returns `x` minus one, wrapping Long/MIN_VALUE to Long/MAX_VALUE (#1076);
  otherwise as `dec`."
  [x]
  (unchecked-subtract x 1))

(defn unchecked-negate
  "Returns the negation of `x`; Long/MIN_VALUE is its own negation (#1076).
  Other numbers negate as `-` does."
  [x]
  (if (int? x)
    (__cljn-bits 17 0 x)
    (- x)))

(defn bit-shift-left
  "Returns the 64-bit Long `x` shifted left by `n` bits, discarding the bits
  shifted out (#890). As on the JVM, only the low six bits of `n` count, so a
  shift by 64 returns `x` and a shift by -1 is a shift by 63. A non-integer
  operand throws IllegalArgumentException."
  [x n]
  (bit-op 5 x n))

(defn bit-shift-right
  "Returns the 64-bit Long `x` shifted right by `n` bits, copying the sign
  bit into the vacated high bits (#890). Only the low six bits of `n` count,
  as on the JVM. A non-integer operand throws IllegalArgumentException."
  [x n]
  (bit-op 6 x n))

(defn unsigned-bit-shift-right
  "Returns the 64-bit Long `x` shifted right by `n` bits, filling the vacated
  high bits with zeros, Java's `>>>` (#890). Only the low six bits of `n`
  count. A non-integer operand throws IllegalArgumentException."
  [x n]
  (bit-op 7 x n))

(defn bit-test
  "Returns true when bit `n` of the 64-bit Long `x` is set (#890). Only the
  low six bits of `n` count, as on the JVM. A non-integer operand throws
  IllegalArgumentException."
  [x n]
  (bit-op 8 x n))

(defn bit-set
  "Returns the 64-bit Long `x` with bit `n` set (#890). Only the low six bits
  of `n` count. A non-integer operand throws IllegalArgumentException."
  [x n]
  (bit-op 9 x n))

(defn bit-clear
  "Returns the 64-bit Long `x` with bit `n` cleared (#890). Only the low six
  bits of `n` count. A non-integer operand throws IllegalArgumentException."
  [x n]
  (bit-op 10 x n))

(defn bit-flip
  "Returns the 64-bit Long `x` with bit `n` inverted (#890). Only the low six
  bits of `n` count. A non-integer operand throws IllegalArgumentException."
  [x n]
  (bit-op 11 x n))

(defn tagged-literal
  "Returns a clojure.lang.TaggedLiteral of symbol `tag` and `form` (#752), the
  value `clojure.edn/read-string` gives `#tag form` with `{:default
  tagged-literal}`. It compares and hashes by tag and form, prints as `#tag
  form`, and `(:tag t)` and `(:form t)` read it back; other keys look up nil.
  A tag that is not a symbol throws IllegalArgumentException, where the JVM
  throws ClassCastException."
  [tag form]
  (if (symbol? tag)
    (__cljn-host-object 'clojure.lang.TaggedLiteral [tag form])
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "tagged-literal: tag must be a symbol: " tag) nil nil))))

(defn tagged-literal?
  "Returns true when `x` is a clojure.lang.TaggedLiteral built by
  `tagged-literal` (#752)."
  [x]
  (= 'clojure.lang.TaggedLiteral (__cljn-host-object-class x)))

(defn byte
  "Coerces number `x` to a java.lang.Byte (#461): an immediate native value that
  arithmetic widens to a Long and that `=` and hashed collections treat as the
  Long of the same value. A double truncates toward zero. Values outside
  -128..127 throw IllegalArgumentException `Value out of range for byte: x`, as
  on the JVM; `unchecked-byte` truncates instead. A non-number is a fatal
  numeric error, where the JVM throws ClassCastException."
  [x]
  (if (and (<= -128 x) (<= x 127))
    (unchecked-byte x)
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "Value out of range for byte: " x) nil nil))))

(defn short
  "Coerces number or char `x` to a short (#1313): the Long of the same value,
  where the JVM returns a java.lang.Short, so `class` reads java.lang.Long. A
  double truncates toward zero. Values outside -32768..32767 throw
  IllegalArgumentException `Value out of range for short: x`, as on the JVM."
  [x]
  (let [n (if (char? x) (int x) x)]
    (if (and (<= -32768 n) (<= n 32767))
      (long n)
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "Value out of range for short: " x) nil nil)))))

(defn float
  "Coerces number `x` to a float (#1355): the double of the same value, where
  the JVM returns a java.lang.Float of reduced precision, so `class` reads
  java.lang.Double and no precision is lost. A value of larger magnitude
  than Float/MAX_VALUE, infinities included, throws IllegalArgumentException
  `Value out of range for float: x`, as on the JVM; NaN passes."
  [x]
  (let [d (double x)
        limit 3.4028234663852886E38]
    (if (< limit (abs d))
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "Value out of range for float: " x) nil nil))
      d)))

(defn __cljn-inst-literal
  "Returns a java.util.Date host object whose slot 0 is `millis`, the
  milliseconds since the Unix epoch the reader computes from an `#inst`
  literal (#90). The runtime compares and hashes instants by `millis` and
  prints them in UTC; unlike Clojure/JVM, `millis` is not validated here,
  because only the reader calls this function."
  [millis]
  (__cljn-host-object 'java.util.Date [millis]))

(defn- date-object?
  "Whether `x` is a java.util.Date, as an `#inst` literal reads (#90), a
  java.sql.Timestamp (#897) or a java.sql.Date (#1348), whose slot 0 holds its
  epoch milliseconds."
  [x]
  (contains? '#{java.util.Date java.sql.Timestamp java.sql.Date}
             (__cljn-host-object-class x)))

(defn- instant-object?
  "Whether `x` is a java.time.Instant (#1314), whose slots hold its
  ISO_INSTANT text and its epoch milliseconds."
  [x]
  (= 'java.time.Instant (__cljn-host-object-class x)))

(defn inst?
  "Returns true when `x` is an instant: a java.util.Date as an `#inst` literal
  reads (#90), a java.sql.Timestamp (#897), a java.sql.Date (#1348) or a
  java.time.Instant (#1314)."
  [x]
  (or (date-object? x) (instant-object? x)))

(defn inst-ms
  "Returns the milliseconds since the Unix epoch of instant `inst` (#90); a
  java.time.Instant keeps millisecond precision only (#1314). Any other value
  throws IllegalArgumentException, as the JVM's Inst protocol does for a class
  without an implementation."
  [inst]
  (cond
    (date-object? inst) (__cljn-host-object-slot inst 0)
    (instant-object? inst) (__cljn-host-object-slot inst 1)
    :else
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "No implementation of method: :inst-ms* of protocol: "
                                "#'clojure.core/Inst found for class: "
                                (if (nil? inst) "nil" (class inst)))
                           nil nil))))

;; -- Emulated date classes (#897) ---------------------------------------------
;; java.util.GregorianCalendar, java.util.TimeZone and java.sql.Timestamp, as
;; tools.reader's default_data_readers.clj builds instants. They resolve only
;; under `build --emulated-jdk-classes`, the default (#893). The arithmetic is
;; the hybrid calendar of GregorianCalendar (Gregorian from 1582-10-15, Julian
;; before, astronomical years), as the reader's `#inst` (instant_calendar.rs)
;; and the runtime printer (98_host_objects.c) use it. The default time zone is
;; UTC natively, where the JVM uses the system zone.

(defn- floor-div
  "The largest integer not above `a` / `b`, for integers `a` and positive `b`."
  [a b]
  (quot (- a (mod a b)) b))

(defn- gregorian-leap?
  "Whether astronomical `year` is a leap year in the Gregorian calendar."
  [year]
  (and (zero? (mod year 4)) (or (not (zero? (mod year 100))) (zero? (mod year 400)))))

(defn- days-before-month
  "The days of a year before the first day of 1-based `month`, in a leap year
  when `leap?`."
  [month leap?]
  (let [before (floor-div (- (* 367 month) 362) 12)]
    (cond (<= month 2) before
          leap? (dec before)
          :else (- before 2))))

(defn- gregorian-fixed
  "The fixed date (day 1 is proleptic Gregorian 0001-01-01) of Gregorian
  `year`-`month`-`day`, `month` 1-based."
  [year month day]
  (let [prior (dec year)]
    (+ (* 365 prior) (floor-div prior 4) (- (floor-div prior 100)) (floor-div prior 400)
       (days-before-month month (gregorian-leap? year)) day)))

(defn- julian-fixed
  "The fixed date of Julian `year`-`month`-`day`, `month` 1-based."
  [year month day]
  (let [prior (dec year)]
    (+ (* 365 prior) (floor-div prior 4) (days-before-month month (zero? (mod year 4)))
       day -2)))

(defn- calendar-fixed
  "The fixed date of lenient fields `year`, 0-based `month` and `day`: the month
  carries into the year and the day counts from the first of the month. As in
  GregorianCalendar, the date is Gregorian when that Gregorian reading falls on
  or after fixed date 577736 (1582-10-15), and Julian otherwise."
  [year month day]
  (let [y (+ year (floor-div month 12))
        m (inc (mod month 12))
        gregorian (+ (gregorian-fixed y m 1) (dec day))]
    (if (>= gregorian 577736)
      gregorian
      (+ (julian-fixed y m 1) (dec day)))))

(defn- fields-millis
  "Milliseconds since the Unix epoch of calendar fields `[year month day hour
  minute second millis]` read in a zone `offset` milliseconds ahead of UTC.
  Every field is lenient, so an overflowing time moves to the next day."
  [[year month day hour minute sec millis] offset]
  (let [day-time (+ (* 1000 (+ (* 60 (+ (* 60 hour) minute)) sec)) millis)]
    (+ (* 86400000 (- (calendar-fixed year month day) 719163)) day-time (- offset))))

(defn- time-zone
  "A java.util.TimeZone host object with slots `[id raw-offset-millis]`."
  [id offset]
  (__cljn-host-object 'java.util.TimeZone [id offset]))

(defn- time-zone?
  "Whether `x` is a TimeZone host object."
  [x]
  (= 'java.util.TimeZone (__cljn-host-object-class x)))

(defn- zone-digits?
  "Whether `text` is one or more ASCII digits."
  [text]
  (and (pos? (count text)) (every? (fn [c] (<= 48 (int c) 57)) text)))

(defn- custom-zone-fields
  "The `[hours minutes]` of custom zone text `text` after `GMT` and the sign, as
  TimeZone parses it: `h`, `hh`, `hmm`, `hhmm`, `h:mm` or `hh:mm`, with hours at
  most 23 and minutes at most 59; nil when malformed."
  [text]
  (let [colon (__cljn-str-index-of text ":" 0)
        head (if colon (subs text 0 colon) text)
        tail (when colon (subs text (inc colon)))
        fields (cond
                 (not (zone-digits? head)) nil
                 colon (when (and (<= (count head) 2) (= 2 (count tail)) (zone-digits? tail))
                         [(decimal-value head) (decimal-value tail)])
                 (<= (count head) 2) [(decimal-value head) 0]
                 (<= (count head) 4) [(quot (decimal-value head) 100) (mod (decimal-value head) 100)])]
    (when (and fields (<= (nth fields 0) 23) (<= (nth fields 1) 59))
      fields)))

(defn- custom-time-zone
  "The zone of `GMT+...` or `GMT-...` id `id`, named `GMT±hh:mm` as the JVM
  normalizes it, or GMT when the offset is malformed, as the JVM falls back."
  [id]
  (let [sign (subs id 3 4)
        fields (custom-zone-fields (subs id 4))]
    (if (nil? fields)
      (time-zone "GMT" 0)
      (let [[hours minutes] fields
            offset (* 60000 (+ (* 60 hours) minutes))]
        (time-zone (format "GMT%s%02d:%02d" sign hours minutes)
                   (if (= "-" sign) (- offset) offset))))))

(defn __cljn-host-TimeZone-getTimeZone-1
  "`(TimeZone/getTimeZone id)`: the zone `GMT` or `UTC`, or a custom zone
  `GMT±h[h][:mm]`; a malformed custom offset gives GMT, as on the JVM. Region
  ids such as `America/Sao_Paulo` need the tz database and throw
  IllegalArgumentException, where the JVM returns the region's zone."
  [id]
  (cond
    (not (string? id)) (host-unsupported "getTimeZone" id)
    (or (= "GMT" id) (= "UTC" id)) (time-zone id 0)
    (and (> (count id) 3) (or (= "GMT+" (subs id 0 4)) (= "GMT-" (subs id 0 4))))
    (custom-time-zone id)
    :else (throw (host-throwable 'java.lang.IllegalArgumentException
                                 (str "TimeZone/getTimeZone: fuso " id
                                      " não suportado nativamente; use GMT, UTC ou GMT±hh:mm")
                                 nil nil))))

(defn __cljn-host-getID-0
  "`(.getID zone)`: the id of TimeZone `zone`, such as `GMT+05:30`."
  [zone]
  (if (time-zone? zone) (__cljn-host-object-slot zone 0) (host-unsupported "getID" zone)))

(defn __cljn-host-getRawOffset-0
  "`(.getRawOffset zone)`: the offset of TimeZone `zone` from UTC in milliseconds."
  [zone]
  (if (time-zone? zone) (__cljn-host-object-slot zone 1) (host-unsupported "getRawOffset" zone)))

(defn- calendar?
  "Whether `x` is a GregorianCalendar host object, with slots `[fields zone
  millis]`: the field vector `[year month day hour minute second millis]`, the
  TimeZone, and the computed instant or nil."
  [x]
  (= 'java.util.GregorianCalendar (__cljn-host-object-class x)))

(declare install-calendar-print! install-timestamp-print!)

(defn- new-calendar
  "A GregorianCalendar in UTC, the native default zone, with fields `fields`;
  a field that is not an integer throws `:unsupported-host-call`. Installs the
  calendar's print-method first."
  [fields]
  (when-let [bad (first (remove integer? fields))]
    (host-unsupported "GregorianCalendar." bad))
  (install-calendar-print!)
  (__cljn-host-object 'java.util.GregorianCalendar [fields (time-zone "UTC" 0) nil]))

(defn __cljn-host-new-GregorianCalendar-3
  "`(GregorianCalendar. year month day)`: midnight of that date, `month` 0-based."
  [year month day]
  (new-calendar [year month day 0 0 0 0]))

(defn __cljn-host-new-GregorianCalendar-5
  "`(GregorianCalendar. year month day hour minute)`, `month` 0-based."
  [year month day hour minute]
  (new-calendar [year month day hour minute 0 0]))

(defn __cljn-host-new-GregorianCalendar-6
  "`(GregorianCalendar. year month day hour minute second)`, `month` 0-based.
  Fields are lenient: an overflow carries into the next larger field."
  [year month day hour minute sec]
  (new-calendar [year month day hour minute sec 0]))

(defn __cljn-host-Calendar-YEAR
  "`Calendar/YEAR`, field code 1."
  []
  1)

(defn __cljn-host-Calendar-MONTH
  "`Calendar/MONTH`, field code 2."
  []
  2)

(defn __cljn-host-Calendar-DAY_OF_MONTH
  "`Calendar/DAY_OF_MONTH`, field code 5."
  []
  5)

(defn __cljn-host-Calendar-HOUR_OF_DAY
  "`Calendar/HOUR_OF_DAY`, field code 11."
  []
  11)

(defn __cljn-host-Calendar-MINUTE
  "`Calendar/MINUTE`, field code 12."
  []
  12)

(defn __cljn-host-Calendar-SECOND
  "`Calendar/SECOND`, field code 13."
  []
  13)

(defn __cljn-host-Calendar-MILLISECOND
  "`Calendar/MILLISECOND`, field code 14."
  []
  14)

;; Calendar field code -> index in a calendar's field vector.
(def ^:private calendar-field-index
  {1 0, 2 1, 5 2, 11 3, 12 4, 13 5, 14 6})

(defn- calendar-millis!
  "The instant of calendar `c` in milliseconds since the Unix epoch, computed
  from its fields in its zone and cached until a field changes."
  [c]
  (or (__cljn-host-object-slot c 2)
      (__cljn-host-object-set! c 2 (fields-millis (__cljn-host-object-slot c 0)
                                                  (__cljn-host-object-slot (__cljn-host-object-slot c 1) 1)))))

(declare array-list? array-list-set array-list-get)

(defn- calendar-set
  "`(.set calendar field value)`: stores integer `value` in field `field` (one of
  the registered Calendar field constants) and clears the computed instant;
  returns nil. Other fields throw IllegalArgumentException, where the JVM
  supports every Calendar field."
  [c field value]
  (let [index (get calendar-field-index field)]
    (when-not (calendar? c) (host-unsupported "set" c))
    (when-not (and index (integer? value))
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "Calendar.set: campo " field " não suportado nativamente")
                             nil nil)))
    (__cljn-host-object-set! c 0 (assoc (__cljn-host-object-slot c 0) index value))
    (__cljn-host-object-set! c 2 nil)
    nil))

(defn __cljn-host-set-2
  "Replaces an ArrayList element or updates a supported Calendar field."
  [target index value]
  (if (array-list? target)
    (array-list-set target index value)
    (calendar-set target index value)))

(declare date-format?)

(defn __cljn-host-setTimeZone-1
  "`(.setTimeZone target zone)`: sets TimeZone `zone` of a Calendar or a
  SimpleDateFormat (#898); returns nil. As on the JVM, a calendar keeps a
  computed instant, and otherwise reads its stored fields in the new zone."
  [target zone]
  (when-not (or (calendar? target) (date-format? target)) (host-unsupported "setTimeZone" target))
  (when-not (time-zone? zone) (host-unsupported "setTimeZone" zone))
  (__cljn-host-object-set! target 1 zone)
  nil)

(defn __cljn-host-getTimeInMillis-0
  "`(.getTimeInMillis calendar)`: the instant of the calendar's fields in its
  zone, in milliseconds since the Unix epoch."
  [c]
  (if (calendar? c) (calendar-millis! c) (host-unsupported "getTimeInMillis" c)))

(defn- timestamp?
  "Whether `x` is a java.sql.Timestamp host object, with slots `[millis nanos]`:
  the `getTime` milliseconds and the nanoseconds of the second."
  [x]
  (= 'java.sql.Timestamp (__cljn-host-object-class x)))

(defn __cljn-host-new-Timestamp-1
  "`(Timestamp. millis)`: the instant `millis`, its sub-second part as nanos.
  Unlike the JVM, two Timestamps compare by identity. Installs the Timestamp's
  print-method first."
  [millis]
  (if (integer? millis)
    (do (install-timestamp-print!)
        (__cljn-host-object 'java.sql.Timestamp [millis (* 1000000 (mod millis 1000))]))
    (host-unsupported "Timestamp." millis)))

(defn __cljn-host-getNanos-0
  "`(.getNanos ts)`: the nanoseconds of Timestamp `ts` within its second."
  [ts]
  (if (timestamp? ts) (__cljn-host-object-slot ts 1) (host-unsupported "getNanos" ts)))

(defn __cljn-host-setNanos-1
  "`(.setNanos ts nanos)`: sets the nanoseconds of Timestamp `ts` within its
  second, and so its milliseconds; returns nil. `nanos` outside 0..999999999
  throws IllegalArgumentException with the JVM message."
  [ts nanos]
  (when-not (timestamp? ts) (host-unsupported "setNanos" ts))
  (when-not (and (integer? nanos) (<= 0 nanos 999999999))
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           "nanos > 999999999 or < 0" nil nil)))
  (__cljn-host-object-set! ts 0 (+ (* 1000 (floor-div (__cljn-host-object-slot ts 0) 1000))
                                   (quot nanos 1000000)))
  (__cljn-host-object-set! ts 1 nanos)
  nil)

;; -- Emulated SimpleDateFormat (#898) -----------------------------------------
;; java.text.SimpleDateFormat for tools.reader's patterns, behind
;; `build --emulated-jdk-classes` (#893). A formatter is a host object with
;; slots `[tokens zone]`: literal strings and `[letter count]` fields.

(defn- march-based-date
  "The `[year month day]` of day `doy` (0 is March 1) of the March-based year
  `year`; January and February belong to the next calendar year."
  [year doy]
  (let [mp (quot (+ (* 5 doy) 2) 153)
        month (if (< mp 10) (+ mp 3) (- mp 9))]
    [(if (<= month 2) (inc year) year) month (inc (- doy (quot (+ (* 153 mp) 2) 5)))]))

(defn- gregorian-date
  "The Gregorian `[year month day]` `shifted` days after 0000-03-01
  (H. Hinnant's civil_from_days, 400-year cycles of 146097 days)."
  [shifted]
  (let [era (floor-div shifted 146097)
        doe (- shifted (* era 146097))
        yoe (quot (+ (- doe (quot doe 1460)) (quot doe 36524) (- (quot doe 146096))) 365)]
    (march-based-date (+ yoe (* 400 era))
                      (- doe (+ (* 365 yoe) (quot yoe 4) (- (quot yoe 100)))))))

(defn- julian-date
  "The Julian `[year month day]` `shifted` days after Julian 0000-03-01: 4-year
  cycles of 1461 days."
  [shifted]
  (let [era (floor-div shifted 1461)
        doe (- shifted (* era 1461))
        yoe (quot (- doe (quot doe 1460)) 365)]
    (march-based-date (+ yoe (* 4 era)) (- doe (* 365 yoe)))))

(defn- instant-fields
  "The local fields `[year month day hour minute second millis]` of instant
  `millis` in a zone `offset` milliseconds ahead of UTC, with an astronomical
  year and a 1-based month, in the hybrid calendar of GregorianCalendar."
  [millis offset]
  (let [local (+ millis offset)
        days (floor-div local 86400000)
        day-time (- local (* days 86400000))
        fixed (+ days 719163)
        date (if (>= fixed 577736) (gregorian-date (+ fixed 305)) (julian-date (+ fixed 307)))]
    (conj date (quot day-time 3600000) (mod (quot day-time 60000) 60)
          (mod (quot day-time 1000) 60) (mod day-time 1000))))

(defn- date-pattern-error
  "Throws IllegalArgumentException with `message`, as SimpleDateFormat rejects a
  pattern."
  [message]
  (throw (host-throwable 'java.lang.IllegalArgumentException message nil nil)))

(defn- quoted-pattern-text
  "Returns `[end text]` for the quoted literal of `pattern` whose text starts at
  `i`, after its opening quote: `end` follows the closing quote and `''` inside
  is one quote. A missing closing quote throws `Unterminated quote`."
  [pattern i]
  (loop [j i text ""]
    (let [c (when (< j (count pattern)) (subs pattern j (inc j)))]
      (cond
        (nil? c) (date-pattern-error "Unterminated quote")
        (not= "'" c) (recur (inc j) (str text c))
        (= "''" (subs pattern j (min (+ j 2) (count pattern)))) (recur (+ j 2) (str text "'"))
        :else [(inc j) text]))))

(defn- ascii-letter?
  "Whether the one-character string `c` is an ASCII letter."
  [c]
  (let [code (int (first c))]
    (or (<= 65 code 90) (<= 97 code 122))))

(defn- date-pattern-field
  "The token `[letter count]` of a run of `count` letters `letter`; a letter that
  is not a SimpleDateFormat pattern letter throws `Illegal pattern character`."
  [letter n]
  (when (nil? (__cljn-str-index-of "GyYMLwWDdFEuaHkKhmsSzZX" letter 0))
    (date-pattern-error (str "Illegal pattern character '" letter "'")))
  [letter n])

(defn- date-pattern-tokens
  "The tokens of SimpleDateFormat pattern `pattern`, as the JDK compiles it:
  literal strings, including quoted text and `''`, and `[letter count]` fields."
  [pattern]
  (loop [i 0 tokens []]
    (if (>= i (count pattern))
      tokens
      (let [c (subs pattern i (inc i))]
        (cond
          (= "''" (subs pattern i (min (+ i 2) (count pattern)))) (recur (+ i 2) (conj tokens "'"))
          (= "'" c) (let [[end text] (quoted-pattern-text pattern (inc i))]
                      (recur end (conj tokens text)))
          (ascii-letter? c) (let [end (scan-chars pattern i c)]
                              (recur end (conj tokens (date-pattern-field c (- end i)))))
          :else (recur (inc i) (conj tokens c)))))))

(defn- check-native-date-field
  "Throws IllegalArgumentException for field token `token` of a `formatter`
  class pattern (`SimpleDateFormat` or `DateTimeFormatter`) outside the
  native letters `y M d H m s S` or a textual month (`MMM`), which the JVM
  formats but the native formatters do not."
  [formatter token]
  (let [[letter n] token]
    (when (or (nil? (__cljn-str-index-of "yMdHmsS" letter 0)) (and (= "M" letter) (> n 2)))
      (date-pattern-error (str formatter ": o campo " (apply str (repeat n letter))
                               " não é suportado nativamente; use as letras y M d H m s S")))))

(defn __cljn-host-new-SimpleDateFormat-1
  "`(SimpleDateFormat. pattern)`: a formatter in UTC, the native default zone.
  Illegal letters and unterminated quotes throw IllegalArgumentException with
  the JVM message; valid letters other than `y M d H m s S`, and textual months,
  throw IllegalArgumentException, where the JVM formats them."
  [pattern]
  (when-not (string? pattern) (host-unsupported "SimpleDateFormat." pattern))
  (let [tokens (date-pattern-tokens pattern)]
    (doseq [field (remove string? tokens)] (check-native-date-field "SimpleDateFormat" field))
    (__cljn-host-object 'java.text.SimpleDateFormat [tokens (time-zone "UTC" 0)])))

(defn- date-format?
  "Whether `x` is a SimpleDateFormat host object."
  [x]
  (= 'java.text.SimpleDateFormat (__cljn-host-object-class x)))

(defn- zero-padded
  "The decimal text of natural `n` with leading zeros up to `width` digits."
  [n width]
  (let [text (str n)]
    (str (apply str (repeat (- width (count text)) "0")) text)))

(defn- date-field-text
  "The text of field token `[letter count]` for local fields `[year month day
  hour minute second millis]`: the year of the era (two digits for `yy`), and
  numbers zero-padded to `count` digits."
  [[letter n] [year month day hour minute sec millis]]
  (let [era-year (if (pos? year) year (- 1 year))]
    (case letter
      "y" (if (= 2 n) (zero-padded (mod era-year 100) 2) (zero-padded era-year n))
      "M" (zero-padded month n)
      "d" (zero-padded day n)
      "H" (zero-padded hour n)
      "m" (zero-padded minute n)
      "s" (zero-padded sec n)
      "S" (zero-padded millis n))))

(defn- simple-date-format
  "The text of `instant` (a Date, a Timestamp or epoch milliseconds) in
  SimpleDateFormat `f`'s pattern and zone; another argument throws
  `:unsupported-host-call`."
  [f instant]
  (let [millis (cond (date-object? instant) (inst-ms instant)
                     (integer? instant) instant
                     :else (host-unsupported "format" instant))
        fields (instant-fields millis (__cljn-host-object-slot (__cljn-host-object-slot f 1) 1))]
    (apply str (map (fn [token] (if (string? token) token (date-field-text token fields)))
                    (__cljn-host-object-slot f 0)))))

(defn- iso-year-text
  "The ISO-8601 text of astronomical `year`: four digits, a `+` above 9999
  and a `-` before year 0, as java.time prints years."
  [year]
  (cond
    (> year 9999) (str "+" year)
    (neg? year) (str "-" (zero-padded (- year) 4))
    :else (zero-padded year 4)))

(defn- iso-fields
  "The UTC fields `[year month day hour minute second millis]` of epoch
  `millis` in the proleptic Gregorian calendar of java.time, with an
  astronomical year and a 1-based month."
  [millis]
  (let [days (floor-div millis 86400000)
        day-time (- millis (* days 86400000))
        [year month day] (gregorian-date (+ days 719163 305))]
    [year month day (quot day-time 3600000) (mod (quot day-time 60000) 60)
     (mod (quot day-time 1000) 60) (mod day-time 1000)]))

(defn- iso-local-text
  "The ISO-8601 local date-time text of UTC fields `[year month day hour
  minute second millis]`, without a fraction: `2024-01-02T03:04:05`."
  [[year month day hour minute sec]]
  (str (iso-year-text year) "-" (zero-padded month 2) "-" (zero-padded day 2)
       "T" (zero-padded hour 2) ":" (zero-padded minute 2) ":" (zero-padded sec 2)))

(defn- iso-instant-text
  "The DateTimeFormatter/ISO_INSTANT text of epoch `millis` in the proleptic
  Gregorian calendar, with the milliseconds as a fraction only when nonzero:
  `2024-01-02T03:04:05.678Z` (#1314)."
  [millis]
  (let [fields (iso-fields millis)
        fraction (nth fields 6)]
    (str (iso-local-text fields)
         (if (zero? fraction) "" (str "." (zero-padded fraction 3))) "Z")))

(defn- instant-of
  "The java.time.Instant of epoch `millis`: slot 0 holds its text, which `str`
  and `pr` show, and slot 1 the milliseconds."
  [millis]
  (__cljn-host-object 'java.time.Instant [(iso-instant-text millis) millis]))

(defn __cljn-host-Instant-ofEpochMilli-1
  "`(Instant/ofEpochMilli millis)`: the java.time.Instant of integer `millis`
  (#1314). Another argument throws `:unsupported-host-call`."
  [millis]
  (if (integer? millis)
    (instant-of millis)
    (host-unsupported "ofEpochMilli" millis)))

(defn __cljn-host-toInstant-0
  "`(.toInstant d)`: the java.time.Instant of Date or Timestamp `d`, at
  millisecond precision (#1314), a Timestamp's nanoseconds dropped, or of
  ZonedDateTime `d` (#1348). A java.sql.Date throws
  UnsupportedOperationException without a message, as on the JVM; another
  receiver throws `:unsupported-host-call`."
  [d]
  (cond
    (= 'java.sql.Date (__cljn-host-object-class d))
    (throw (host-throwable 'java.lang.UnsupportedOperationException nil nil nil))
    (date-object? d) (instant-of (inst-ms d))
    (= 'java.time.ZonedDateTime (__cljn-host-object-class d))
    (instant-of (__cljn-host-object-slot d 0))
    :else (host-unsupported "toInstant" d)))

;; -- java.sql.Date and its day in UTC (#1348) ---------------------------------
;; clojure.data.json converts a java.sql.Date with
;; `(.toInstant (.atStartOfDay (.toLocalDate d) (ZoneId/systemDefault)))`.
;; The native default zone is UTC, so a LocalDate is its epoch day (slot 0)
;; and a ZonedDateTime the epoch milliseconds of its instant (slot 0).

(defn __cljn-host-new-Date-1
  "`(Class. millis)` for class symbol `cls`, java.util.Date or java.sql.Date,
  which share this constructor (#1352): the instant of epoch `millis`, an
  `inst?` whose `inst-ms` and `.getTime` are `millis`. A java.util.Date is the
  value an `#inst` literal reads (#1352); a java.sql.Date (#1348), unlike the
  JVM, prints as `#object`, not as an `#inst`, and its `str` is not the
  `yyyy-mm-dd` text. Another argument throws `:unsupported-host-call`."
  [cls millis]
  (if (integer? millis)
    (__cljn-host-object cls [millis])
    (host-unsupported "Date." millis)))

(declare __cljn-host-System-currentTimeMillis-0)

(defn __cljn-host-new-Date-0
  "`(java.util.Date.)`: the current instant, at millisecond precision (#1352);
  class symbol `cls` is always java.util.Date, which alone has this
  constructor."
  [cls]
  (__cljn-host-object cls [(__cljn-host-System-currentTimeMillis-0)]))

(defn __cljn-host-toLocalDate-0
  "`(.toLocalDate d)`: the java.time.LocalDate of java.sql.Date `d` in UTC, the
  native default zone (#1348). Another receiver throws `:unsupported-host-call`."
  [d]
  (if (= 'java.sql.Date (__cljn-host-object-class d))
    (__cljn-host-object 'java.time.LocalDate [(floor-div (inst-ms d) 86400000)])
    (host-unsupported "toLocalDate" d)))

(defn __cljn-host-ZoneId-systemDefault-0
  "`(ZoneId/systemDefault)`: the native default zone, always UTC (#1348),
  where the JVM reads `user.timezone` and the TZ environment variable."
  []
  (__cljn-host-object 'java.time.ZoneId ["UTC"]))

(defn __cljn-host-atStartOfDay-1
  "`(.atStartOfDay date zone)`: the java.time.ZonedDateTime of the first instant
  of LocalDate `date` in ZoneId `zone`, which is always UTC (#1348). Other
  arguments throw `:unsupported-host-call`."
  [date zone]
  (if (and (= 'java.time.LocalDate (__cljn-host-object-class date))
           (= 'java.time.ZoneId (__cljn-host-object-class zone)))
    (__cljn-host-object 'java.time.ZonedDateTime
                        [(* (__cljn-host-object-slot date 0) 86400000)])
    (host-unsupported "atStartOfDay" date)))

(defn __cljn-host-toEpochMilli-0
  "`(.toEpochMilli i)`: the epoch milliseconds of java.time.Instant `i`
  (#1314). Another receiver throws `:unsupported-host-call`."
  [i]
  (if (instant-object? i)
    (inst-ms i)
    (host-unsupported "toEpochMilli" i)))

(defn __cljn-host-DateTimeFormatter-ISO_INSTANT
  "`DateTimeFormatter/ISO_INSTANT`: the formatter that `.format` applies to a
  java.time.Instant (#1314). Each read builds an equal formatter, where the
  JVM returns one shared object."
  []
  (__cljn-host-object 'java.time.format.DateTimeFormatter ["ISO_INSTANT"]))

(defn __cljn-host-DateTimeFormatter-ISO_LOCAL_DATE_TIME
  "`DateTimeFormatter/ISO_LOCAL_DATE_TIME`: the formatter of a
  ZonedDateTime's local date and time, `2024-01-02T03:04:05.6`, the fraction
  without trailing zeros and omitted when zero (#1351)."
  []
  (__cljn-host-object 'java.time.format.DateTimeFormatter ["ISO_LOCAL_DATE_TIME"]))

(defn __cljn-host-DateTimeFormatter-ofPattern-1
  "`(DateTimeFormatter/ofPattern pattern)`: a formatter of ZonedDateTimes in
  `pattern` (#1351), slot 0 its tokens. Quoted text and the letters
  `y M d H m s S` are supported, `S` the leading digits of the fraction of a
  second; other letters and textual months throw IllegalArgumentException,
  where the JVM formats them, illegal letters throw with the SimpleDateFormat
  message, and the optional-section brackets `[ ]` are literal text."
  [pattern]
  (when-not (string? pattern) (host-unsupported "ofPattern" pattern))
  (let [tokens (date-pattern-tokens pattern)]
    (doseq [field (remove string? tokens)] (check-native-date-field "DateTimeFormatter" field))
    (__cljn-host-object 'java.time.format.DateTimeFormatter [tokens])))

(defn __cljn-host-ZoneId-of-1
  "`(ZoneId/of id)`: the zone `id`, which natively is a UTC zone only: `GMT`,
  `UTC` or `Z` (#1351). Another id throws `:unsupported-host-call`, where the
  JVM reads its time-zone database."
  [id]
  (if (contains? #{"GMT" "UTC" "Z"} id)
    (__cljn-host-object 'java.time.ZoneId [id])
    (host-unsupported "ZoneId/of" id)))

(defn __cljn-host-atZone-1
  "`(.atZone instant zone)`: the java.time.ZonedDateTime of java.time.Instant
  `instant` in ZoneId `zone`, always a UTC zone (#1351), slot 0 its epoch
  milliseconds. Other arguments throw `:unsupported-host-call`."
  [instant zone]
  (if (and (instant-object? instant) (= 'java.time.ZoneId (__cljn-host-object-class zone)))
    (__cljn-host-object 'java.time.ZonedDateTime [(inst-ms instant)])
    (host-unsupported "atZone" instant)))

(defn- without-trailing-zeros
  "The text `s` without its trailing `0` characters."
  [s]
  (if (= "0" (subs s (dec (count s))))
    (recur (subs s 0 (dec (count s))))
    s))

(defn- pattern-field-text
  "The text of DateTimeFormatter field token `[letter count]` for UTC fields
  `fields`: `S` is the leading `count` digits of the fraction of a second,
  zero-filled past the milliseconds; other letters as in SimpleDateFormat."
  [[letter n :as token] fields]
  (if (= "S" letter)
    (let [digits (str (zero-padded (nth fields 6) 3) (apply str (repeat n "0")))]
      (subs digits 0 n))
    (date-field-text token fields)))

(defn- zoned-format
  "The text of ZonedDateTime `zoned` in DateTimeFormatter `f`: ISO_INSTANT,
  ISO_LOCAL_DATE_TIME or a pattern of `ofPattern` (#1351)."
  [f zoned]
  (let [millis (__cljn-host-object-slot zoned 0)
        fields (iso-fields millis)
        kind (__cljn-host-object-slot f 0)
        fraction (nth fields 6)]
    (cond
      (= "ISO_INSTANT" kind) (iso-instant-text millis)
      (= "ISO_LOCAL_DATE_TIME" kind)
      (str (iso-local-text fields)
           (if (zero? fraction) "" (without-trailing-zeros (str "." (zero-padded fraction 3)))))
      :else (apply str (map (fn [token] (if (string? token) token (pattern-field-text token fields)))
                            kind)))))

(defn- temporal-format
  "The text of `temporal` in DateTimeFormatter `f`: a java.time.Instant only
  in ISO_INSTANT (#1314), a ZonedDateTime in any (#1351); another argument
  throws `:unsupported-host-call`, where the JVM throws
  UnsupportedTemporalTypeException."
  [f temporal]
  (cond
    (= 'java.time.ZonedDateTime (__cljn-host-object-class temporal)) (zoned-format f temporal)
    (and (instant-object? temporal) (= "ISO_INSTANT" (__cljn-host-object-slot f 0)))
    (__cljn-host-object-slot temporal 0)
    :else (host-unsupported "format" temporal)))

(defn __cljn-host-format-1
  "`(.format formatter instant)`: the text of `instant` (a Date, a Timestamp or
  epoch milliseconds) in a SimpleDateFormat's pattern and zone, or of a
  java.time value in a DateTimeFormatter (#1314); `(.format zoned formatter)`,
  the text of ZonedDateTime `zoned` in DateTimeFormatter `formatter` (#1351).
  Eager. Another receiver or argument throws `:unsupported-host-call`."
  [f instant]
  (let [receiver (__cljn-host-object-class f)]
    (cond
      (date-format? f) (simple-date-format f instant)
      (= 'java.time.format.DateTimeFormatter receiver) (temporal-format f instant)
      (and (= 'java.time.ZonedDateTime receiver)
           (= 'java.time.format.DateTimeFormatter (__cljn-host-object-class instant)))
      (zoned-format instant f)
      :else (host-unsupported "format" f))))

(defn- formatted-instant
  "Returns `[millis offset]` of `%t` argument `arg`: a Calendar's instant and the
  offset of its zone, or a Date, Timestamp or epoch milliseconds in UTC. Other
  arguments throw `:invalid-input`, where the JVM throws
  IllegalFormatConversionException."
  [arg]
  (cond
    (calendar? arg) [(calendar-millis! arg)
                     (__cljn-host-object-slot (__cljn-host-object-slot arg 1) 1)]
    (inst? arg) [(inst-ms arg) 0]
    (integer? arg) [arg 0]
    :else (throw (ex-info (str "format: %t requer Calendar, Date ou milissegundos, não "
                               (type arg))
                          {:kind :invalid-input}))))

(defn- zone-offset-text
  "The `+hhmm` text of a zone `offset` milliseconds ahead of UTC, as `%tz`."
  [offset]
  (let [minutes (quot (if (neg? offset) (- offset) offset) 60000)]
    (str (if (neg? offset) "-" "+") (zero-padded (quot minutes 60) 2)
         (zero-padded (mod minutes 60) 2))))

(defn- date-suffix-text
  "The text of date conversion suffix `suffix` for local fields `[year month day
  hour minute second millis]` in a zone `offset` ms ahead of UTC: `Y` is the
  year of the era in at least four digits, `F` is `Y-m-d` and `T` is `H:M:S`."
  [suffix [year month day hour minute sec millis] offset]
  (let [y (zero-padded (if (pos? year) year (- 1 year)) 4)]
    (case suffix
      "F" (str y "-" (zero-padded month 2) "-" (zero-padded day 2))
      "T" (str (zero-padded hour 2) ":" (zero-padded minute 2) ":" (zero-padded sec 2))
      "Y" y
      "m" (zero-padded month 2)
      "d" (zero-padded day 2)
      "H" (zero-padded hour 2)
      "M" (zero-padded minute 2)
      "S" (zero-padded sec 2)
      "L" (zero-padded millis 3)
      "z" (zone-offset-text offset)
      (throw (ex-info (str "format: conversão %t" suffix " não suportada")
                      {:kind :invalid-input})))))

(defn- date-conversion-text
  "The text of `format` conversion `conversion`, `t` or `T` (upper case) and a
  suffix, applied to instant `arg` (#900)."
  [conversion arg]
  (let [[millis offset] (formatted-instant arg)
        text (date-suffix-text (subs conversion 1) (instant-fields millis offset) offset)]
    (if (= "T" (subs conversion 0 1)) (__cljn-str-upper text) text)))

(defn __cljn-host-getTime-0
  "`(.getTime d)` on a java.util.Date, the value of an `#inst` literal (#895), or
  a Timestamp: its milliseconds since the Unix epoch. On a Calendar (#897), the
  java.util.Date of its instant. Another receiver throws `ex-info` with
  `{:kind :unsupported-host-call}`, where the JVM throws IllegalArgumentException.
  Only resolved under `build --emulated-jdk-classes`, the default (#893)."
  [d]
  (cond
    (inst? d) (inst-ms d)
    (calendar? d) (__cljn-inst-literal (calendar-millis! d))
    :else (host-unsupported "getTime" d)))

(defn __cljn-host-new-throwable-0
  "`(Class.)` for Throwable class symbol `cls`: no message and no cause."
  [cls]
  (host-throwable cls nil nil nil))

(defn __cljn-deftype-long
  "Coerces a primitive deftype field to a Native fixnum. Finite doubles
  truncate toward zero. Values outside the fixnum range and non-numbers
  throw ExceptionInfo instead of the JVM's cast exceptions."
  [value]
  (cond
    (integer? value) (long value)
    (and (float? value)
         (<= -4611686018427387904.0 value)
         (< value 4611686018427387904.0))
    (long value)
    :else (throw (ex-info "valor inválido para campo long" {:kind :invalid-field-value}))))

(defn __cljn-host-new-throwable-1
  "`(Class. x)` for Throwable class symbol `cls`: a string or nil `x` is the
  message; a throwable `x` is the cause and its `toString` the message, as on the
  JVM. Other arguments throw `:unsupported-host-call`."
  [cls x]
  (cond
    (or (nil? x) (string? x)) (host-throwable cls x nil nil)
    (throwable? x) (host-throwable cls (str x) x nil)
    :else (host-unsupported (str cls ".") x)))

(defn __cljn-host-new-throwable-2
  "`(Class. message cause)` for Throwable class symbol `cls`."
  [cls message cause]
  (host-throwable cls message cause nil))

(defn __cljn-host-new-ExceptionInfo-2
  "`(clojure.lang.ExceptionInfo. message data)`: the same value as `ex-info`."
  [message data]
  (ex-info message data))

(defn __cljn-host-new-ExceptionInfo-3
  "`(clojure.lang.ExceptionInfo. message data cause)`: the same value as `ex-info`."
  [message data cause]
  (ex-info message data cause))

(defn- throwable-slot
  "Slot `i` of throwable `t` for host member `member`; other receivers throw
  `:unsupported-host-call`."
  [t i member]
  (if (throwable? t) (__cljn-host-object-slot t i) (host-unsupported member t)))

(defn __cljn-host-getMessage-0
  "`(.getMessage t)`: the message of throwable `t`, or nil."
  [t]
  (throwable-slot t 0 "getMessage"))

(defn __cljn-host-getCause-0
  "`(.getCause t)`: the cause of throwable `t`, or nil."
  [t]
  (throwable-slot t 1 "getCause"))

(declare thread? object-array)

(defn- unknown-frame
  "A StackTraceElement of method `method-name` of class `class-name`, without
  file or line (-1)."
  [class-name method-name]
  (__cljn-host-object 'java.lang.StackTraceElement [class-name method-name nil -1]))

(defn __cljn-host-getStackTrace-0
  "`(.getStackTrace t)` of a Throwable or Thread `t`: a fresh native Object[] of
  StackTraceElements (#1292), as `alength`, `aget` and `Arrays/copyOfRange`
  take it. Native frames are not reported, so a Throwable's array is empty and
  a Thread's holds only the two frames the JVM's starts with:
  `java.lang.Thread.getStackTrace` and its caller, `cljn.native.unknown`,
  both without file or line."
  [t]
  (cond
    (throwable? t) (object-array 0)
    (thread? t) (object-array [(unknown-frame "java.lang.Thread" "getStackTrace")
                               (unknown-frame "cljn.native" "unknown")])
    :else (host-unsupported "getStackTrace" t)))

(defn __cljn-host-setStackTrace-1
  "`(.setStackTrace t frames)` of a Throwable `t`: returns nil and discards
  `frames`, since native exceptions report no frames (#1230); `getStackTrace`
  stays empty, where the JVM returns the given frames."
  [t _frames]
  (if (throwable? t) nil (host-unsupported "setStackTrace" t)))

(defn __cljn-host-getData-0
  "`(.getData e)`: the data map of ExceptionInfo `e`."
  [e]
  (if (= 'clojure.lang.ExceptionInfo (__cljn-host-object-class e))
    (__cljn-host-object-slot e 2)
    (host-unsupported "getData" e)))

(defn- java-bean
  "The map of the readable JavaBean properties of Java handle `x`, keyed by
  property name keywords, from `Invoke.bean` (#603). Eager: every getter runs
  now."
  [x]
  (loop [m {} s (seq (__cljn-jvm 2 "cljn.bridge.Invoke" ["bean" x]))]
    (if s
      (recur (assoc m (keyword (first s)) (first (next s))) (next (next s)))
      m)))

(defn bean
  "Returns the JavaBean properties of Throwable `x` as a map (#365): `:cause`,
  `:class`, `:localizedMessage`, `:message`, `:stackTrace` (empty: native frames
  are not reported), `:suppressed` (empty) and, for ExceptionInfo, `:data`. With
  `--jvm-interop`, a Java handle gives the map of its readable properties, found
  by `java.beans.Introspector` as on the JVM (#603). The JVM returns a live proxy
  map over any object; natively the map is eager, so every getter runs when
  `bean` is called, and other values throw `:unsupported-host-call`."
  [x]
  (cond
    (__cljn-jvm 5 x nil) (java-bean x)
    (throwable? x)
    (let [message (__cljn-host-getMessage-0 x)
          props {:cause (__cljn-host-getCause-0 x) :class (class x)
                 :localizedMessage message :message message
                 :stackTrace [] :suppressed []}]
      (if (= 'clojure.lang.ExceptionInfo (class x))
        (assoc props :data (__cljn-host-getData-0 x))
        props))
    :else (host-unsupported "bean" x)))

;; -- Single-threaded futures (ADR-0023 runtime, #432) -----------------------
;; Native programs have one thread, so `future-call` runs its function before it
;; returns. A future is a host object of class `clojure.core$future_call$reify`
;; with slots [succeeded? value-or-thrown].

(defn- future-object?
  "Whether `x` is a future from `future-call`."
  [x]
  (= 'clojure.core$future_call$reify (__cljn-host-object-class x)))

(defn- future-outcome
  "`[true v]` when calling `f` returns `v`, `[false e]` when it throws `e`."
  [f]
  (try [true (f)] (catch Throwable e [false e])))

(defn future-call
  "Calls the no-argument function `f` and returns a future holding its value or
  what it threw; `future` expands to `(future-call (fn [] body...))`. Eager: the
  body has run when this returns, on the calling thread, where the JVM runs it on
  the agent pool; a body that blocks or never ends blocks the caller. A
  non-function `f` throws `:unsupported-host-call`, where the JVM fails on deref.
  There is no `future-cancel`."
  [f]
  (if (fn? f)
    (__cljn-host-object 'clojure.core$future_call$reify (future-outcome f))
    (host-unsupported "future-call" f)))

(defn- future-value
  "The value of future `fut`, or a java.util.concurrent.ExecutionException over
  what its body threw, as `deref` of a failed JVM future throws."
  [fut]
  (let [outcome (__cljn-host-object-slot fut 1)]
    (if (__cljn-host-object-slot fut 0)
      outcome
      (throw (host-throwable 'java.util.concurrent.ExecutionException
                             (str outcome) outcome nil)))))

(defn future?
  "Returns true when `x` is a future from `future` or `future-call`."
  [x]
  (future-object? x))

(defn future-done?
  "Returns true for future `fut`, whose body has always run (#432). Other values
  throw `:unsupported-host-call`, where the JVM throws ClassCastException."
  [fut]
  (if (future-object? fut) true (host-unsupported "future-done?" fut)))

(defn shutdown-agents
  "Returns nil. Native programs have no agent thread pool to stop (#432); JVM
  programs call it so that pending futures do not delay their exit."
  []
  nil)

(defn __cljn-host-new-StackTraceElement-4
  "`(StackTraceElement. class-name method-name file-name line)`: a stack frame
  value; `str` gives `class.method(file:line)`."
  [class-name method-name file-name line]
  (__cljn-host-object 'java.lang.StackTraceElement [class-name method-name file-name line]))

(defn- frame-slot
  "Slot `i` of StackTraceElement `e` for host member `member`; other receivers
  throw `:unsupported-host-call`."
  [e i member]
  (if (= 'java.lang.StackTraceElement (__cljn-host-object-class e))
    (__cljn-host-object-slot e i)
    (host-unsupported member e)))

(defn __cljn-host-getClassName-0
  "`(.getClassName e)`: the class name of StackTraceElement `e`."
  [e]
  (frame-slot e 0 "getClassName"))

(defn __cljn-host-getMethodName-0
  "`(.getMethodName e)`: the method name of StackTraceElement `e`."
  [e]
  (frame-slot e 1 "getMethodName"))

(defn __cljn-host-getFileName-0
  "`(.getFileName e)`: the file name of StackTraceElement `e`, or nil."
  [e]
  (frame-slot e 2 "getFileName"))

;; -- Statics and AtomicLong (ADR-0021 slice 4, #326) -----------------------
;; A static member `Class/member` with n arguments is `__cljn-host-<Class>-<member>-<n>`.
;; Integers are 64-bit Longs, fixnums or boxes (ADR-0026): `int` and `long` are the same type.

(defn- arithmetic-error
  "Throws java.lang.ArithmeticException with `message`."
  [message]
  (throw (host-throwable 'java.lang.ArithmeticException message nil nil)))

(defn __cljn-host-Math-floorDiv-2
  "`(Math/floorDiv x y)`: the largest integer not above x / y. A zero `y` throws
  ArithmeticException \"/ by zero\"; non-integers throw `:unsupported-host-call`."
  [x y]
  (cond
    (not (and (integer? x) (integer? y))) (host-unsupported "floorDiv" x)
    (zero? y) (arithmetic-error "/ by zero")
    :else (let [q (quot x y)]
            (if (and (not= x (* q y)) (not= (neg? x) (neg? y))) (dec q) q))))

(defn- number-format-error
  "Throws java.lang.NumberFormatException with `message`."
  [message]
  (throw (host-throwable 'java.lang.NumberFormatException message nil nil)))

;; -- Integer tower coercions and promoting arithmetic (ADR-0027, #911) -----

(defn- radix-digit?
  "Whether character `c` is an ASCII digit of `radix` (2..36): `0-9`, then
  letters of either case, as Character/digit reads them."
  [c radix]
  (let [n (int c)]
    (< (cond
         (<= 48 n 57) (- n 48)
         (<= 97 n 122) (- n 87)
         (<= 65 n 90) (- n 55)
         :else 36)
       radix)))

(defn- radix-group-width
  "The digits of `radix` that java.math.BigInteger parses per 32-bit group
  (its digitsPerInt table)."
  [radix]
  (nth [0 0 30 19 15 13 11 11 10 9 9 8 8 8 8 7 7 7 7 7 7 7 6 6 6 6 6 6 6 6 6 6 6 6 6 6 5]
       radix))

(defn- first-bad-digit-group
  "The group of digit string `t` in `radix` that java.math.BigInteger rejects
  first: the text is split into groups of `radix-group-width` digits after a
  leading group of the remainder (or a full group), and the first group with
  a non-digit is returned."
  [t radix]
  (let [width (radix-group-width radix)
        lead (let [r (rem (count t) width)] (if (zero? r) width r))]
    (loop [from 0 size lead]
      (let [group (subs t from (min (count t) (+ from size)))]
        (if (or (not (every? #(radix-digit? % radix) group)) (>= (+ from size) (count t)))
          group
          (recur (+ from size) width))))))

(defn- big-text-error-message
  "The NumberFormatException message of `new BigInteger(s, radix)` for
  malformed text `s`: an embedded sign, an empty magnitude, or the first
  group with a non-digit after leading zeros are skipped, naming the radix
  when it is not 10, as Integer/parseInt does."
  [s radix]
  (let [body (if (contains? #{\- \+} (first s)) (subs s 1) s)
        digits (apply str (drop-while #(= % \0) body))]
    (cond
      (some #{\- \+} body) "Illegal embedded sign character"
      (empty? body) "Zero length BigInteger"
      :else (str "For input string: \"" (first-bad-digit-group digits radix) "\""
                 (if (= radix 10) "" (str " under radix " radix))))))

(defn- integer-from-text
  "The integer that decimal string `s` spells, as `java?` selects: a
  java.math.BigInteger or a clojure.lang.BigInt. Malformed text throws
  NumberFormatException with the JVM's message."
  [s java?]
  (or (__cljn-bigint-parse s 10 java?)
      (number-format-error (big-text-error-message s 10))))

(defn- double-integer
  "The integer part of double `d` as `__cljn-double-to-integer` reads it, from
  its shortest decimal digits; NaN and the infinities throw the
  NumberFormatException of `BigDecimal/valueOf`."
  [d java?]
  (or (__cljn-double-to-integer d java?)
      (number-format-error
       (str "Character " (if (== d d) "I" "N")
            " is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark."))))

(defn- ratio-cast-error
  "Throws the ClassCastException of casting non-Ratio `x` to clojure.lang.Ratio,
  with the JVM's message for a java.lang or a clojure.lang class."
  [x]
  (let [c (str (type x))
        java-base? (= "java." (subs c 0 (min 5 (count c))))
        where (if java-base?
                (str c " is in module java.base of loader 'bootstrap'; ")
                (str c " and "))]
    (throw (host-throwable 'java.lang.ClassCastException
                           (str "class " c " cannot be cast to class clojure.lang.Ratio ("
                                where
                                (if java-base? "clojure.lang.Ratio is" "clojure.lang.Ratio are")
                                " in unnamed module of loader 'app')")
                           nil nil))))

(declare __cljn-not-fn-hook!)

(defn- throw-not-fn
  "Throws the exception of calling `f`, a value that is not a function (#963):
  the JVM's ClassCastException from `(class f)` to clojure.lang.IFn, or for nil
  a NullPointerException without the JVM's call-site message. The runtime calls
  it as its hook; never returns."
  [f]
  (when (nil? f)
    (throw (host-throwable 'java.lang.NullPointerException nil nil nil)))
  (let [c (str (class f))
        java-base? (= "java." (subs c 0 (min 5 (count c))))]
    (throw (host-throwable 'java.lang.ClassCastException
                           (str "class " c " cannot be cast to class clojure.lang.IFn ("
                                (if java-base?
                                  (str c " is in module java.base of loader 'bootstrap'; clojure.lang.IFn is")
                                  (str c " and clojure.lang.IFn are"))
                                " in unnamed module of loader 'app')")
                           nil nil))))

(__cljn-not-fn-hook! throw-not-fn)

(defn- class-module
  "The module text of the JVM's ClassCastException message for class name `c`:
  the java.base module for a java.* class, the application loader otherwise."
  [c]
  (if (= "java." (subs c 0 (min 5 (count c))))
    "module java.base of loader 'bootstrap'"
    "unnamed module of loader 'app'"))

(defn- class-cast-message
  "The JVM's message of casting an instance of class name `c` to class name
  `target`, naming the module of each class or their shared module."
  [c target]
  (let [from (class-module c)
        to (class-module target)]
    (str "class " c " cannot be cast to class " target " ("
         (if (= from to)
           (str c " and " target " are in " from)
           (str c " is in " from "; " target " is in " to))
         ")")))

(declare __cljn-cast-hook!)

(defn- throw-cast-error
  "Throws the exception of using `x` as an instance of a class (#1062): for
  nil, the NullPointerException whose message is `detail`; otherwise the JVM's
  ClassCastException to the class named `detail`. The runtime calls it as its
  cast hook; never returns."
  [detail x]
  (throw (if (nil? x)
           (host-throwable 'java.lang.NullPointerException detail nil nil)
           (let [source (str (class x))]
             (host-throwable 'java.lang.ClassCastException
                             (class-cast-message (if (= source "clojure.lang.ISeq")
                                                   "clojure.lang.PersistentList"
                                                   source)
                                                 detail)
                             nil nil)))))

(__cljn-cast-hook! throw-cast-error)

(declare __cljn-arity-hook!)

(defn- throw-arity-error
  "Throws the JVM's clojure.lang.ArityException of passing `n` arguments to
  `target`: the JVM name string of a compiled function, or the keyword,
  symbol or collection called as a function, named by itself or by its class
  (#1064). The runtime calls it as its arity hook; never returns. It names the
  class with `name` rather than `.getName`, whose File arm needs the regex
  module, so a program without regex does not link it (#1212)."
  [n target]
  (throw (host-throwable 'clojure.lang.ArityException
                         (str "Wrong number of args (" n ") passed to: "
                              (cond (string? target) target
                                    (keyword? target) target
                                    :else (name (class target))))
                         nil nil)))

(__cljn-arity-hook! throw-arity-error)

(declare __cljn-stack-overflow-hook!)

(defn- throw-stack-overflow
  "Throws the JVM's java.lang.StackOverflowError, without a message. The
  runtime calls it as its stack-overflow hook when a compiled function entry
  finds the native stack below its limit (#1100); never returns."
  []
  (throw (host-throwable 'java.lang.StackOverflowError nil nil nil)))

(__cljn-stack-overflow-hook! throw-stack-overflow)

(defn- integer-argument-error
  "Throws the JVM's IllegalArgumentException of `even?` or `odd?` given `n`,
  which is not an integer."
  [n]
  (throw (host-throwable 'java.lang.IllegalArgumentException
                         (str "Argument must be an integer: " n)
                         nil nil)))

(declare __cljn-no-method-hook!)

(defn- simple-class-name
  "The part of class name string `n` after its last dot."
  [n]
  (loop [i (dec (count n))]
    (cond
      (neg? i) n
      (= \. (nth n i)) (subs n (inc i))
      :else (recur (dec i)))))

(defn- message-ends-with?
  "Whether string `s` ends with string `suffix`."
  [s suffix]
  (let [n (count s) k (count suffix)]
    (and (<= k n) (= suffix (subs s (- n k))))))

(defn- throw-no-method
  "Throws the JVM's type error of `x`. A `missing` that ends with `: ` is
  followed by the class name of `x`, `nil` for nil; another is the whole
  message, as `symbol`'s `no conversion to symbol` (#1063). A protocol method
  without an implementation (#1057), a seq coercion of a value that is not
  seqable (#1061) and `symbol` throw IllegalArgumentException with the fully
  qualified name; `nth` and `count` on an unsupported value throw
  UnsupportedOperationException with the simple name. The runtime calls it as
  its hook; never returns."
  [missing x]
  (let [c (if (nil? x) "nil" (str (class x)))]
    (throw (cond
             (message-ends-with? missing "on this type: ")
             (host-throwable 'java.lang.UnsupportedOperationException
                             (str missing (simple-class-name c)) nil nil)
             (message-ends-with? missing ": ")
             (host-throwable 'java.lang.IllegalArgumentException
                             (str missing c) nil nil)
             :else (host-throwable 'java.lang.IllegalArgumentException missing nil nil)))))

(__cljn-no-method-hook! throw-no-method)

(defn numerator
  "Returns the numerator of Ratio `r`, a java.math.BigInteger carrying the
  sign. Any other value throws ClassCastException, as on the JVM."
  [r]
  (or (__cljn-ratio-part r 0) (ratio-cast-error r)))

(defn denominator
  "Returns the positive denominator of Ratio `r`, a java.math.BigInteger. Any
  other value throws ClassCastException, as on the JVM."
  [r]
  (or (__cljn-ratio-part r 1) (ratio-cast-error r)))

(defn __cljn-host-numerator-0
  "`(.numerator r)`: the numerator of Ratio `r`, as `numerator` (#1304)."
  [r]
  (numerator r))

(defn __cljn-host-denominator-0
  "`(.denominator r)`: the denominator of Ratio `r`, as `denominator` (#1304)."
  [r]
  (denominator r))

(defn- integer-tower-coerce
  "Converts number or string `x` to the integer of its value, a
  java.math.BigInteger when `java?` and otherwise a clojure.lang.BigInt, as
  `bigint` and `biginteger` do. nil throws NullPointerException and other
  values IllegalArgumentException, with the JVM's messages."
  [x java?]
  (cond
    (string? x) (integer-from-text x java?)
    (integer? x) (__cljn-bigint-parse (__cljn-integer-to-string x 10) 10 java?)
    (float? x) (double-integer x java?)
    (ratio? x) (integer-tower-coerce (quot (numerator x) (denominator x)) java?)
    (decimal? x) (integer-tower-coerce (__cljn-bigdec-integer x) java?)
    (nil? x) (throw (host-throwable 'java.lang.NullPointerException
                                    "Cannot invoke \"String.length()\" because \"val\" is null"
                                    nil nil))
    :else (throw (host-throwable 'java.lang.IllegalArgumentException
                                 "No matching ctor found for class java.math.BigInteger"
                                 nil nil))))

(defn bigint
  "Returns `x` as a clojure.lang.BigInt: a BigInt unchanged, an integer of the
  same value, a double truncated toward zero from its shortest decimal digits
  (as `BigDecimal/valueOf`), a Ratio or BigDecimal truncated toward zero
  (#912, #914), or a string of decimal digits with an optional sign. Eager.
  Malformed strings, NaN and infinities throw NumberFormatException, nil
  NullPointerException and other values IllegalArgumentException, as on the
  JVM."
  [x]
  (if (__cljn-bigint? x) x (integer-tower-coerce x false)))

(defn __cljn-bigint-literal
  "The clojure.lang.BigInt of a BigInt literal (#14): `42N`, `0x1FN` or an
  integer beyond 64 bits, which the reader encodes as this call with the
  canonical decimal `text`. Parses `text` on each evaluation; never fails for
  reader-produced text."
  [text]
  (__cljn-bigint-parse text 10 false))

(defn __cljn-ratio-literal
  "The number of a ratio literal (#16), which the reader encodes as this call
  with the canonical decimal texts `n` (numerator) and `d` (denominator,
  nonzero): a normalized clojure.lang.Ratio, or for an integral quotient a
  Long when it fits 64 bits and a clojure.lang.BigInt otherwise, as the JVM
  reader divides (`4/2` is `2`). Recomputes the quotient on each evaluation."
  [n d]
  (let [q (/ (__cljn-bigint-literal n) (__cljn-bigint-literal d))]
    (if (and (not (ratio? q)) (<= -9223372036854775808 q 9223372036854775807))
      (long q)
      q)))

(defn bigdec
  "Returns `x` as a java.math.BigDecimal (ADR-0027, #914): a BigDecimal
  unchanged, an integer at scale 0, a Ratio as its exact decimal expansion, a
  double as `BigDecimal/valueOf` (the decimal its shortest text spells, so
  `(bigdec 0.1)` is 0.1M) and a string as `new BigDecimal(String)`, with an
  optional sign, point and exponent. Eager. A Ratio without a finite expansion
  throws ArithmeticException; malformed strings, NaN and infinities throw
  NumberFormatException; nil throws NullPointerException and other values
  IllegalArgumentException, with the JVM's messages. `*math-context*` is
  Planned (#915)."
  [x]
  (let [d (__cljn-to-bigdec x)]
    (cond
      (some? d) d
      (nil? x) (throw (host-throwable 'java.lang.NullPointerException
                                      "Cannot invoke \"Object.getClass()\" because \"val\" is null"
                                      nil nil))
      :else (throw (host-throwable 'java.lang.IllegalArgumentException
                                   "No matching ctor found for class java.math.BigDecimal"
                                   nil nil)))))

(defn- ten-power
  "10 to the nonnegative integer `n`, a clojure.lang.BigInt."
  [n]
  (reduce * 1N (repeat n 10)))

(defn- decimal-ratio
  "The exact rational value of BigDecimal `d` (#1304), read from its text
  `[sign]digits[.digits][E[sign]n]`: a Ratio, or a clojure.lang.BigInt when
  integral, as the JVM's `rationalize` divides the unscaled value by 10 to the
  scale."
  [d]
  (let [text (str d)
        e (__cljn-str-index-of text "E" 0)
        mantissa (if e (subs text 0 e) text)
        dot (__cljn-str-index-of mantissa "." 0)
        digits (if dot (str (subs mantissa 0 dot) (subs mantissa (inc dot))) mantissa)
        scale (- (if dot (- (count mantissa) dot 1) 0) (if e (long (bigint (subs text (inc e)))) 0))]
    (if (pos? scale)
      (/ (bigint digits) (ten-power scale))
      (* (bigint digits) (ten-power (- scale))))))

(defn rationalize
  "Returns the exact rational value of number `n` (#1304): a double through
  its shortest decimal text, as `BigDecimal/valueOf`, and a BigDecimal as a
  Ratio, or a clojure.lang.BigInt when integral; any other number unchanged.
  Eager, as on the JVM."
  [n]
  (cond
    (float? n) (decimal-ratio (bigdec n))
    (decimal? n) (decimal-ratio n)
    :else n))

(defn __cljn-bigdec-literal
  "The java.math.BigDecimal of a BigDecimal literal (#15) such as `3.14M`,
  which the reader encodes as this call with the token's `text` without the
  suffix: `(bigdec text)`, so the digits and exponent fix the unscaled value
  and scale as `new BigDecimal(String)` does. Parses on each evaluation; never
  fails for reader-produced text."
  [text]
  (bigdec text))

(defn biginteger
  "Returns `x` as a java.math.BigInteger, converted as `bigint` converts it; a
  BigInteger is returned unchanged. A BigInteger prints without the `N`
  suffix and equals the BigInt and Long of the same value."
  [x]
  (if (= 1022 (__cljn-class-code x)) x (integer-tower-coerce x true)))

;; -- Emulated numeric-tower interop (ADR-0027 §8, #917) -----------------
;; The members of java.math.BigInteger, clojure.lang.BigInt,
;; clojure.lang.Numbers and java.math.BigDecimal that tools.reader's number
;; reader and rewrite-clj use. The analyzer resolves them only under
;; `--emulated-jdk-classes`, the default (#893).

(defn- big-integer-receiver
  "Returns `x` when it is a java.math.BigInteger; otherwise throws the
  `:unsupported-host-call` error of `member`, where the JVM fails reflection."
  [member x]
  (if (= 1022 (__cljn-class-code x)) x (host-unsupported member x)))

(defn __cljn-host-new-BigInteger-2
  "`(BigInteger. s radix)`: the java.math.BigInteger that string `s` spells in
  `radix` (2..36), with an optional sign. Eager. A radix out of range,
  malformed text and an embedded sign throw NumberFormatException with the
  JDK's messages; a non-string `s` throws `:unsupported-host-call`."
  [s radix]
  (cond
    (not (string? s)) (host-unsupported "BigInteger." s)
    (not (<= 2 radix 36)) (number-format-error "Radix out of range")
    :else (or (__cljn-bigint-parse s radix true)
              (number-format-error (big-text-error-message s radix)))))

(defn __cljn-host-new-BigInteger-1
  "`(BigInteger. s)`: `(BigInteger. s 10)`."
  [s]
  (__cljn-host-new-BigInteger-2 s 10))

(defn __cljn-host-negate-0
  "`(.negate b)`: the java.math.BigInteger `-b` of BigInteger `b`. Another
  receiver throws `:unsupported-host-call`."
  [b]
  (biginteger (- (big-integer-receiver "negate" b))))

(defn __cljn-host-bitLength-0
  "`(.bitLength b)`: the bits of the minimal two's-complement form of
  BigInteger or clojure.lang.BigInt (#1304) `b`, sign excluded: those of `b`,
  or of `-b - 1` when negative. Another receiver throws
  `:unsupported-host-call`."
  [b]
  (let [x (if (__cljn-bigint? b) b (big-integer-receiver "bitLength" b))
        m (if (neg? x) (- -1 x) x)]
    (if (zero? m) 0 (count (__cljn-integer-to-string m 2)))))

(defn __cljn-host-longValue-0
  "`(.longValue n)`: integer `n` (Long, BigInt or BigInteger) as a Long,
  keeping its low 64 bits in two's complement as Number.longValue does, so
  2^64 - 1 is -1. Another receiver throws `:unsupported-host-call`."
  [n]
  (cond
    (int? n) n
    (integer? n) (let [two-64 (bigint "18446744073709551616")
                       m (mod n two-64)]
                   (long (if (> m 9223372036854775807) (- m two-64) m)))
    :else (host-unsupported "longValue" n)))

(defn- power-of-two
  "The BigInt 2^`n` for a non-negative integer `n`, by repeated squaring."
  [n]
  (loop [result 1N base 2N n n]
    (cond
      (zero? n) result
      (odd? n) (recur (*' result base) (*' base base) (quot n 2))
      :else (recur result (*' base base) (quot n 2)))))

(defn __cljn-host-shiftLeft-1
  "`(.shiftLeft b n)`: the java.math.BigInteger `b * 2^n` of BigInteger `b`; a
  negative `n` shifts right, rounding toward negative infinity as
  BigInteger.shiftRight does (#1002). Eager. Another receiver throws
  `:unsupported-host-call`."
  [b n]
  (let [x (big-integer-receiver "shiftLeft" b)]
    (biginteger (if (neg? n)
                  (floor-div x (power-of-two (- n)))
                  (*' x (power-of-two n))))))

(defn __cljn-host-toString-1
  "`(.toString b radix)`: the text of BigInteger `b` in `radix`, or in radix
  10 when `radix` is outside 2..36, as BigInteger.toString(int). Another
  receiver throws `:unsupported-host-call`."
  [b radix]
  (__cljn-integer-to-string (big-integer-receiver "toString" b)
                            (if (<= 2 radix 36) radix 10)))

(defn __cljn-host-BigInt-fromBigInteger-1
  "`(BigInt/fromBigInteger b)`: BigInteger `b` as a clojure.lang.BigInt, which
  keeps its class even when it fits a Long. Another argument throws
  `:unsupported-host-call`."
  [b]
  (bigint (big-integer-receiver "fromBigInteger" b)))

(defn __cljn-host-Numbers-reduceBigInt-1
  "`(Numbers/reduceBigInt n)`: BigInt `n` as a Long when it fits 64 bits,
  otherwise as a java.math.BigInteger, as clojure.lang.Numbers returns the
  BigInt's parts. Another argument throws `:unsupported-host-call`."
  [n]
  (cond
    (not (__cljn-bigint? n)) (host-unsupported "reduceBigInt" n)
    (<= -9223372036854775808 n 9223372036854775807) (long n)
    :else (biginteger n)))

(defn- java-trim
  "String `s` without the leading and trailing characters at or below U+0020,
  as String.trim removes them."
  [s]
  (let [blank? (fn [c] (<= (int c) 32))
        start (count (take-while blank? s))
        end (- (count s) (count (take-while blank? (reverse s))))]
    (if (< start end) (subs s start end) "")))

(defn- double-special
  "The double that trimmed text `t` names among Double.parseDouble's specials,
  an optionally signed NaN or Infinity; nil for any other text."
  [t]
  (cond
    (contains? #{"NaN" "+NaN" "-NaN"} t) Double/NaN
    (contains? #{"Infinity" "+Infinity"} t) Double/POSITIVE_INFINITY
    (= "-Infinity" t) Double/NEGATIVE_INFINITY
    :else nil))

(defn- decimal-text-double
  "The nearest double of decimal text `t` read as `new BigDecimal(t)`, -0.0
  for a negative zero; nil when `t` is malformed. The bootstrap interpreter,
  which has no BigDecimal, defines this helper natively (#1259)."
  [t]
  (let [x (try (bigdec t) (catch NumberFormatException _ nil))]
    (cond
      (nil? x) nil
      (and (zero? x) (= \- (first t))) -0.0
      :else (double x))))

(defn __cljn-host-Double-parseDouble-1
  "`(Double/parseDouble s)`: the nearest double of string `s` after trimming,
  as Double.parseDouble: decimal digits with an optional sign, point,
  exponent and `d`/`f` suffix, or a signed NaN or Infinity. Eager. Blank text
  throws NumberFormatException \"empty String\" and malformed text \"For
  input string\", as on the JVM. Hexadecimal floating-point text is
  malformed natively, and an exponent beyond the 32-bit range throws as
  BigDecimal does, where the JVM rounds to zero or Infinity."
  [s]
  (let [t (java-trim s)
        body (if (contains? #{\d \D \f \F} (last t)) (subs t 0 (dec (count t))) t)
        d (or (double-special t) (decimal-text-double body))]
    (cond
      (empty? t) (number-format-error "empty String")
      (some? d) d
      :else (number-format-error (str "For input string: \"" t "\"")))))

(defn __cljn-host-new-BigDecimal-1
  "`(BigDecimal. x)`: string `x` as `new BigDecimal(String)` (`bigdec`, with
  its NumberFormatException messages) or integer `x` at scale 0. A double, for
  which the JVM keeps the exact binary expansion, and other values throw
  `:unsupported-host-call`."
  [x]
  (if (or (string? x) (integer? x)) (bigdec x) (host-unsupported "BigDecimal." x)))

(defn __cljn-host-BigDecimal-valueOf-1
  "`(BigDecimal/valueOf x)`: integer `x` at scale 0, or double `x` from its
  `Double.toString` text, as `bigdec` gives both (#1347). Another argument
  throws `:unsupported-host-call`."
  [x]
  (if (or (integer? x) (float? x)) (bigdec x) (host-unsupported "valueOf" x)))

;; The directed rounding modes of java.math.BigDecimal (#1304), whose
;; values are the JVM's legacy `ROUND_*` constants.
(defn __cljn-host-BigDecimal-ROUND_UP
  "`BigDecimal/ROUND_UP`: 0, rounding away from zero."
  []
  0)

(defn __cljn-host-BigDecimal-ROUND_DOWN
  "`BigDecimal/ROUND_DOWN`: 1, rounding toward zero."
  []
  1)

(defn __cljn-host-BigDecimal-ROUND_CEILING
  "`BigDecimal/ROUND_CEILING`: 2, rounding toward positive infinity."
  []
  2)

(defn __cljn-host-BigDecimal-ROUND_FLOOR
  "`BigDecimal/ROUND_FLOOR`: 3, rounding toward negative infinity."
  []
  3)

(defn- decimal-integer-part
  "The integer BigDecimal `d` rounds to under directed mode `mode`, one of
  the `ROUND_*` values 0 to 3: `d` truncated toward zero, moved one step away
  from zero when the mode asks and `d` is not integral."
  [d mode]
  (let [t (__cljn-bigdec-integer d)
        away (if (neg? d) (dec t) (inc t))]
    (cond
      (== d t) t
      (= mode 0) away
      (= mode 1) t
      (= mode 2) (if (pos? d) (inc t) t)
      :else (if (neg? d) (dec t) t))))

(defn __cljn-host-setScale-2
  "`(.setScale d scale mode)`: BigDecimal `d` at scale 0 rounded with directed
  mode `mode`, `ROUND_UP`, `ROUND_DOWN`, `ROUND_CEILING` or `ROUND_FLOOR`
  (#1304). Another scale or mode, or another receiver, throws
  `:unsupported-host-call`, since the native BigDecimal has no general
  rescaling."
  [d scale mode]
  (if (and (decimal? d) (= scale 0) (contains? #{0 1 2 3} mode))
    (bigdec (decimal-integer-part d mode))
    (host-unsupported "setScale" d)))

(defn +'
  "Returns the sum of the numbers, folded eagerly from the left. Unlike `+`, a
  Long sum that overflows gives a clojure.lang.BigInt instead of throwing; a
  BigInt operand gives a BigInt and a double operand a double. `(+')` is 0 and
  one argument is returned unchanged."
  ([] 0)
  ([x] x)
  ([x y] (__cljn-promoting-arith 0 x y))
  ([x y & more] (reduce +' (+' x y) more)))

(defn -'
  "Returns `x` minus the remaining numbers, or the negation of a single `x`,
  promoting a Long result that overflows to a clojure.lang.BigInt as `+'`
  does: `(-' Long/MIN_VALUE)` is 9223372036854775808N."
  ([x] (__cljn-promoting-arith 1 0 x))
  ([x y] (__cljn-promoting-arith 1 x y))
  ([x y & more] (reduce -' (-' x y) more)))

(defn *'
  "Returns the product of the numbers, folded eagerly from the left, promoting
  a Long product that overflows to a clojure.lang.BigInt as `+'` does. `(*')`
  is 1 and one argument is returned unchanged."
  ([] 1)
  ([x] x)
  ([x y] (__cljn-promoting-arith 2 x y))
  ([x y & more] (reduce *' (*' x y) more)))

(defn inc'
  "Returns `x` plus one, promoting Long/MAX_VALUE to a clojure.lang.BigInt."
  [x]
  (__cljn-promoting-arith 0 x 1))

(defn dec'
  "Returns `x` minus one, promoting Long/MIN_VALUE to a clojure.lang.BigInt."
  [x]
  (__cljn-promoting-arith 1 x 1))

(defn- radix-digit
  "The value of char `c` as a digit of `radix` (2..36): ASCII `0`-`9`, then `a`-`z`
  or `A`-`Z` from 10; nil for any other char or a value not below `radix`. Unlike
  the JVM's Character/digit, non-ASCII digits are rejected."
  [c radix]
  (let [u (int c)
        d (cond
            (and (<= 48 u) (<= u 57)) (- u 48)
            (and (<= 97 u) (<= u 122)) (- u 87)
            (and (<= 65 u) (<= u 90)) (- u 55))]
    (when (and d (< d radix)) d)))

(defn- radix-digits-value
  "Returns string `s`, an optional sign and digits of `radix`, as an integer in
  [`lo`, `hi`], or nil for any other text or a value out of range. Accumulates
  negatively as the JVM does, so the bound `lo` itself parses without overflow."
  [s radix lo hi]
  (let [n (count s)
        sign (when (pos? n) (nth s 0))
        negative (= sign \-)
        start (if (or negative (= sign \+)) 1 0)
        limit (if negative lo (- hi))]
    (when (< start n)
      (loop [i start acc 0]
        (if (= i n)
          (if negative acc (- acc))
          (let [d (radix-digit (nth s i) radix)]
            (when (and d (>= acc (quot limit radix)) (>= (* acc radix) (+ limit d)))
              (recur (inc i) (- (* acc radix) d)))))))))

(defn- parse-radix-digits
  "Parses string `s` as `radix-digits-value` does, throwing NumberFormatException
  `For input string` instead of returning nil, suffixed `under radix r` outside
  radix 10 (JDK 17+)."
  [s radix lo hi]
  (let [value (radix-digits-value s radix lo hi)]
    (if (nil? value)
      (number-format-error (str "For input string: \"" s "\""
                                (if (= radix 10) "" (str " under radix " radix))))
      value)))

(defn- parse-decimal
  "Parses `s` for static `member` within [`lo`, `hi`]: nil throws
  NumberFormatException \"Cannot parse null string\", a non-string
  `:unsupported-host-call`."
  [member s lo hi]
  (cond
    (nil? s) (number-format-error "Cannot parse null string")
    (string? s) (parse-radix-digits s 10 lo hi)
    :else (host-unsupported member s)))

(defn- java-int?
  "Returns true for native integer values in Java's signed 32-bit int range."
  [x]
  (and (integer? x) (<= -2147483648 x) (<= x 2147483647)))

(defn- signed-radix-text
  "Formats a Java int with a radix from 2 to 36, using lowercase digits."
  [n radix]
  (let [negative? (neg? n)
        alphabet "0123456789abcdefghijklmnopqrstuvwxyz"]
    (loop [remaining (if negative? (- n) n)
           suffix ""]
      (let [digit (mod remaining radix)
            text (str (subs alphabet digit (inc digit)) suffix)
            prefix (quot remaining radix)]
        (if (zero? prefix)
          (if negative? (str "-" text) text)
          (recur prefix text))))))

(defn __cljn-host-Integer-toString-2
  "Formats a signed Java int with radix 2 through 36, defaulting to 10 for
  other int radices. Arguments outside the Java int range throw."
  [n radix]
  (if (and (java-int? n) (java-int? radix))
    (signed-radix-text n (if (and (<= 2 radix) (<= radix 36)) radix 10))
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           "Integer/toString requer inteiros de 32 bits" nil nil))))

(defn __cljn-host-Integer-toString-1
  "Formats a signed Java int in base 10. Out-of-range inputs throw."
  [n]
  (__cljn-host-Integer-toString-2 n 10))

(defn- unsigned-int-text
  "Formats Java int `n` as the unsigned 32-bit value in `radix`, as
  `Integer/toHexString` and its siblings do (#1078); a negative int gives its
  two's complement. A value outside the int range throws
  IllegalArgumentException, naming host member `member`."
  [member n radix]
  (if (java-int? n)
    (signed-radix-text (if (neg? n) (+ n 4294967296) n) radix)
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "Integer/" member " requer inteiros de 32 bits") nil nil))))

(defn __cljn-host-Integer-toHexString-1
  "`(Integer/toHexString n)`: the unsigned hexadecimal text of int `n`, in
  lowercase."
  [n]
  (unsigned-int-text "toHexString" n 16))

(defn __cljn-host-Integer-toBinaryString-1
  "`(Integer/toBinaryString n)`: the unsigned binary text of int `n`."
  [n]
  (unsigned-int-text "toBinaryString" n 2))

(defn __cljn-host-Integer-toOctalString-1
  "`(Integer/toOctalString n)`: the unsigned octal text of int `n`."
  [n]
  (unsigned-int-text "toOctalString" n 8))

(defn __cljn-host-Integer-MIN_VALUE
  "Returns `Integer/MIN_VALUE`, -2^31, as a Long, where the JVM gives an
  Integer (#606)."
  []
  -2147483648)

(defn __cljn-host-Integer-MAX_VALUE
  "Returns `Integer/MAX_VALUE`, 2^31 - 1, as a Long, where the JVM gives an
  Integer (#606)."
  []
  2147483647)

(defn __cljn-host-Long-MIN_VALUE
  "Returns `Long/MIN_VALUE`, -2^63, a boxed Long (ADR-0026)."
  []
  -9223372036854775808)

(defn __cljn-host-Long-MAX_VALUE
  "Returns `Long/MAX_VALUE`, 2^63 - 1, a boxed Long (ADR-0026)."
  []
  9223372036854775807)

(defn __cljn-host-Byte-MIN_VALUE
  "Returns `Byte/MIN_VALUE`, the Byte -128 (#997)."
  []
  (unchecked-byte -128))

(defn __cljn-host-Byte-MAX_VALUE
  "Returns `Byte/MAX_VALUE`, the Byte 127 (#997)."
  []
  (unchecked-byte 127))

(defn __cljn-host-Long-bitCount-1
  "`(Long/bitCount x)`: the number of one bits in the 64-bit two's complement
  of integer `x` (#997). A non-integer throws IllegalArgumentException."
  [x]
  (__cljn-bits 12 (bit-operand x) 0))

(defn __cljn-host-Long-numberOfLeadingZeros-1
  "`(Long/numberOfLeadingZeros x)`: the zero bits above the highest one bit of
  the 64-bit integer `x`; 64 for 0 and 0 for a negative `x` (#997)."
  [x]
  (__cljn-bits 13 (bit-operand x) 0))

(defn __cljn-host-Integer-numberOfLeadingZeros-1
  "`(Integer/numberOfLeadingZeros x)`: the zero bits above the highest one bit
  of `x` coerced with `int`; 32 for 0 and 0 for a negative `x`, as
  math.numeric-tower's `integer-length` reads it (#1271)."
  [x]
  (let [i (int x)]
    (if (neg? i) 0 (- (__cljn-host-Long-numberOfLeadingZeros-1 i) 32))))

(defn __cljn-host-Long-numberOfTrailingZeros-1
  "`(Long/numberOfTrailingZeros x)`: the zero bits below the lowest one bit of
  the 64-bit integer `x`; 64 for 0 (#997)."
  [x]
  (__cljn-bits 14 (bit-operand x) 0))

(defn __cljn-host-Long-reverse-1
  "`(Long/reverse x)`: the 64-bit integer `x` with its bits in the opposite
  order (#997)."
  [x]
  (__cljn-bits 15 (bit-operand x) 0))

(defn __cljn-host-Double-POSITIVE_INFINITY
  "Returns the native double value for Java's positive infinity."
  []
  ##Inf)

(defn __cljn-host-Double-NEGATIVE_INFINITY
  "Returns the native double value for Java's negative infinity."
  []
  ##-Inf)

(defn __cljn-host-Double-NaN
  "Returns the native double value for Java's NaN constant."
  []
  ##NaN)

(defn __cljn-host-Double-MAX_VALUE
  "Returns `Double/MAX_VALUE`, the largest finite double, (2-2^-52)·2^1023."
  []
  1.7976931348623157E308)

(defn __cljn-host-Double-MIN_VALUE
  "Returns `Double/MIN_VALUE`, the smallest positive subnormal double, 2^-1074."
  []
  4.9E-324)

(defn- double-test-operand
  "Returns number `x` for a `Double` static test named `member`; nil throws
  NullPointerException, as unboxing does on the JVM, and other values
  `:unsupported-host-call`."
  [member x]
  (cond
    (number? x) x
    (nil? x) (throw (host-throwable 'java.lang.NullPointerException nil nil nil))
    :else (host-unsupported member x)))

(defn __cljn-host-Double-isNaN-1
  "`(Double/isNaN x)`: true when number `x` is the double NaN, false for any
  other number, integers included. See `double-test-operand` for nil and
  non-numbers."
  [x]
  (let [n (double-test-operand "isNaN" x)]
    (and (float? n) (not (== n n)))))

(defn __cljn-host-Double-isInfinite-1
  "`(Double/isInfinite x)`: true when number `x` is positive or negative
  infinity, false for NaN and any finite number. See `double-test-operand` for
  nil and non-numbers."
  [x]
  (let [n (double-test-operand "isInfinite" x)]
    (and (float? n) (or (== n ##Inf) (== n ##-Inf)))))

(defn __cljn-host-isInfinite-0
  "`(.isInfinite d)`: true when double `d` is positive or negative infinity,
  as Double.isInfinite (#1259). nil throws NullPointerException; another
  receiver, an integer included, throws `:unsupported-host-call`, where the
  JVM's reflection finds no such method."
  [d]
  (cond
    (float? d) (or (== d ##Inf) (== d ##-Inf))
    (nil? d) (throw (host-throwable 'java.lang.NullPointerException nil nil nil))
    :else (host-unsupported "isInfinite" d)))

(defn __cljn-host-isNaN-0
  "`(.isNaN d)`: true when double `d` is NaN, as Double.isNaN (#1294). nil
  throws NullPointerException; another receiver, an integer included, throws
  `:unsupported-host-call`, where the JVM's reflection finds no such method."
  [d]
  (cond
    (float? d) (not (== d d))
    (nil? d) (throw (host-throwable 'java.lang.NullPointerException nil nil nil))
    :else (host-unsupported "isNaN" d)))

(defn __cljn-host-Double-valueOf-1
  "`(Double/valueOf x)`: double `x` itself, or string `x` read as
  `Double/parseDouble` does, throwing its NumberFormatException (#1259).
  Another value, an integer included, throws `:unsupported-host-call`, where
  the JVM's reflection finds no matching overload."
  [x]
  (cond
    (float? x) x
    (string? x) (__cljn-host-Double-parseDouble-1 x)
    :else (host-unsupported "valueOf" x)))

(defn __cljn-host-String-valueOf-1
  "`(String/valueOf x)`: the text of `x` as `str` prints it (#1259). nil
  throws NullPointerException, as the JVM's reflection picks the char[]
  overload for it."
  [x]
  (if (nil? x)
    (throw (host-throwable 'java.lang.NullPointerException nil nil nil))
    (str x)))

(defn- math-op
  "Returns `java.lang.Math` operation `op` of `__cljn-math` (the MATH_* codes of
  runtime/82_math.c) applied to the double values of numbers `x` and `y`,
  checked as the arguments of static `member`: nil throws NullPointerException
  and a non-number `:unsupported-host-call`. Unary operations pass 0 as `y`."
  [member op x y]
  (__cljn-math op (double-test-operand member x) (double-test-operand member y)))

(defn __cljn-host-Math-PI
  "Returns `Math/PI`, the double nearest π."
  []
  3.141592653589793)

(defn __cljn-host-Math-E
  "Returns `Math/E`, the double nearest e."
  []
  2.718281828459045)

(defn __cljn-host-Math-pow-2
  "`(Math/pow x y)`: `x` raised to `y`, as doubles, with Java's special cases
  (`(Math/pow 0.0 -1)` is ##Inf). See `math-op` for operand errors."
  [x y]
  (math-op "pow" 0 x y))

(defn __cljn-host-Math-log-1
  "`(Math/log x)`: the natural logarithm of `x` as a double; ##-Inf for zero
  and ##NaN below it. See `math-op` for operand errors."
  [x]
  (math-op "log" 1 x 0))

(defn __cljn-host-Math-log10-1
  "`(Math/log10 x)`: the base-10 logarithm of `x` as a double. See `math-op`."
  [x]
  (math-op "log10" 8 x 0))

(defn __cljn-host-Math-exp-1
  "`(Math/exp x)`: e raised to `x` as a double. See `math-op` for operand errors."
  [x]
  (math-op "exp" 2 x 0))

(defn __cljn-host-Math-sqrt-1
  "`(Math/sqrt x)`: the square root of `x` as a double; ##NaN below zero and
  -0.0 for -0.0. See `math-op` for operand errors."
  [x]
  (math-op "sqrt" 3 x 0))

(defn __cljn-host-Math-floor-1
  "`(Math/floor x)`: the largest integral double not above `x`, a long `x`
  converted to double; -0.5 gives -1.0. See `math-op` for operand errors."
  [x]
  (math-op "floor" 4 x 0))

(defn __cljn-host-Math-ceil-1
  "`(Math/ceil x)`: the smallest integral double not below `x`; -0.5 gives
  -0.0. See `math-op` for operand errors."
  [x]
  (math-op "ceil" 5 x 0))

(defn __cljn-host-Math-rint-1
  "`(Math/rint x)`: the integral double nearest `x`, ties to even. See
  `math-op` for operand errors."
  [x]
  (math-op "rint" 6 x 0))

(defn __cljn-host-Math-round-1
  "`(Math/round x)`: the long nearest `x`, ties toward positive infinity; 0
  for ##NaN and the Long bounds beyond them. See `math-op` for operand errors."
  [x]
  (math-op "round" 14 x 0))

(defn __cljn-host-Math-signum-1
  "`(Math/signum x)`: -1.0, 0.0 or 1.0 by the sign of `x`, which keeps ##NaN
  and the sign of a zero. See `math-op` for operand errors."
  [x]
  (math-op "signum" 11 x 0))

(defn __cljn-host-Math-scalb-2
  "`(Math/scalb x n)`: `x`·2^`n` as a double, rounded once, as
  `Math.scalb(double, int)`. See `math-op` for operand errors."
  [x n]
  (math-op "scalb" 9 x n))

(defn __cljn-host-Math-getExponent-1
  "`(Math/getExponent x)`: the unbiased binary exponent of double `x`; 1024
  for ##NaN and the infinities, -1023 for zero and subnormals. See `math-op`."
  [x]
  (math-op "getExponent" 10 x 0))

(defn __cljn-host-Math-random-0
  "`(Math/random)`: a pseudo-random double in [0.0, 1.0). Not the JVM's
  sequence and not suitable for cryptography."
  []
  (__cljn-math 15 0 0))

(defn __cljn-host-Math-abs-1
  "`(Math/abs x)`: the absolute value of a long or double `x`, as `abs`:
  Long/MIN_VALUE returns itself and -0.0 gives 0.0. A BigInt, ratio or other
  value throws `:unsupported-host-call`, as no JVM overload matches it."
  [x]
  (if (or (int? x) (float? x))
    (abs x)
    (host-unsupported "abs" (double-test-operand "abs" x))))

(defn __cljn-host-Math-max-2
  "`(Math/max x y)`: the larger of two longs, or, with a double operand, of
  the doubles, ##NaN when either is ##NaN and 0.0 above -0.0. See `math-op`."
  [x y]
  (if (and (int? x) (int? y))
    (if (< x y) y x)
    (math-op "max" 12 x y)))

(defn __cljn-host-Math-min-2
  "`(Math/min x y)`: the smaller of two longs, or, with a double operand, of
  the doubles, ##NaN when either is ##NaN and -0.0 below 0.0. See `math-op`."
  [x y]
  (if (and (int? x) (int? y))
    (if (< y x) y x)
    (math-op "min" 13 x y)))

(defn __cljn-host-Integer-parseInt-1
  "`(Integer/parseInt s)`: decimal string `s` as an integer in the 32-bit range;
  malformed or out-of-range text throws NumberFormatException."
  [s]
  (parse-decimal "parseInt" s -2147483648 2147483647))

(defn __cljn-host-Integer-valueOf-1
  "`(Integer/valueOf s)`: decimal string `s` as an integer in the 32-bit range, as
  `__cljn-host-Integer-parseInt-1` (the JVM boxes the same value)."
  [s]
  (parse-decimal "valueOf" s -2147483648 2147483647))

(def ^:private int-range
  "The inclusive bounds of a Java int, `[lo hi]`."
  [-2147483648 2147483647])

(def ^:private long-range
  "The inclusive bounds of a Java long, `[lo hi]`."
  [-9223372036854775808 9223372036854775807])

(defn- parse-radix
  "Parses string `s` in base `radix` (2..36) within `[lo hi]` for static
  `member`, as Integer.parseInt and Long.parseLong do. Malformed or
  out-of-range text, nil, or a radix outside 2..36 throws
  NumberFormatException with the JVM's message; a non-string `s` throws
  `:unsupported-host-call`."
  [member s radix [lo hi]]
  (cond
    (nil? s) (number-format-error "Cannot parse null string")
    (not (and (string? s) (integer? radix))) (host-unsupported member s)
    (< radix 2) (number-format-error (str "radix " radix " less than Character.MIN_RADIX"))
    (> radix 36) (number-format-error (str "radix " radix " greater than Character.MAX_RADIX"))
    :else (parse-radix-digits s radix lo hi)))

(defn __cljn-host-Integer-valueOf-2
  "`(Integer/valueOf s radix)`: string `s` in base `radix` (2..36) as an integer
  in the 32-bit range, as ring.util.codec parses `%XX` escapes (#452). Failures
  as `parse-radix`."
  [s radix]
  (parse-radix "valueOf" s radix int-range))

(defn __cljn-host-Integer-parseInt-2
  "`(Integer/parseInt s radix)`: string `s` in base `radix` (2..36), with an
  optional sign, as an integer in the 32-bit range (#1130). Failures as
  `parse-radix`."
  [s radix]
  (parse-radix "parseInt" s radix int-range))

(defn __cljn-host-Long-parseLong-2
  "`(Long/parseLong s radix)`: string `s` in base `radix` (2..36), with an
  optional sign, as a 64-bit Long (#1130). Failures as `parse-radix`."
  [s radix]
  (parse-radix "parseLong" s radix long-range))

(defn __cljn-host-Float-parseFloat-1
  "`(Float/parseFloat s)`: the double that `Double/parseDouble` reads from `s`,
  with its NumberFormatException messages (#1130). Native floats are doubles,
  as `float` returns them, where the JVM rounds to a 32-bit float: text that
  no float represents exactly keeps its double precision."
  [s]
  (__cljn-host-Double-parseDouble-1 s))

(defn __cljn-host-byteValue-0
  "`(.byteValue n)`: the low 8 bits of integer `n` as a signed Byte (two's
  complement truncation, as Number.byteValue); a double is first truncated toward
  zero. Other receivers throw `:unsupported-host-call`."
  [n]
  (if (or (integer? n) (float? n))
    (unchecked-byte n)
    (host-unsupported "byteValue" n)))

(defn __cljn-host-Long-parseLong-1
  "`(Long/parseLong s)`: decimal string `s` as a 64-bit Long (ADR-0026); text
  outside the range throws NumberFormatException."
  [s]
  (parse-decimal "parseLong" s -9223372036854775808 9223372036854775807))

(defn __cljn-host-Long-valueOf-1
  "`(Long/valueOf s)`: decimal string `s` as a 64-bit Long, as
  `__cljn-host-Long-parseLong-1` (the JVM boxes the same value)."
  [s]
  (parse-decimal "valueOf" s -9223372036854775808 9223372036854775807))

(defn __cljn-host-new-Long-1
  "`(Long. x)`: integer `x` itself, or decimal text `x` read as
  `Long/parseLong` does, throwing NumberFormatException outside the Long range
  (#997). Another value throws `:unsupported-host-call`, where the JVM's
  reflection throws IllegalArgumentException."
  [x]
  (cond
    (int? x) x
    (string? x) (__cljn-host-Long-parseLong-1 x)
    :else (host-unsupported "Long." x)))

(defn- require-parse-string
  "Returns string `s` or throws the IllegalArgumentException of a core parser."
  [s]
  (if (string? s)
    s
    (throw (host-throwable 'java.lang.IllegalArgumentException
                           (str "Expected string, got " (if (nil? s) "nil" (name (class s))))
                           nil nil))))

(defn parse-long
  "Returns the 64-bit Long of string `s`, an optional sign and decimal digits,
  or nil for any other text or a value outside the Long range, as Clojure 1.11.
  Eager. A non-string throws IllegalArgumentException."
  [s]
  (radix-digits-value (require-parse-string s) 10 -9223372036854775808 9223372036854775807))

(defn parse-double
  "Returns the double denoted by string `s`, or nil for malformed text.
  Eager. A non-string throws IllegalArgumentException. The native host parser
  accepts decimal and special values, with its existing exponent limits."
  [s]
  (let [text (require-parse-string s)]
    (try
      (__cljn-host-Double-parseDouble-1 text)
      (catch NumberFormatException _ nil))))

(defn parse-boolean
  "Returns true for the string `true`, false for `false`, and nil for any
  other string `s`. Eager. A non-string throws IllegalArgumentException."
  [s]
  (case (require-parse-string s)
    "true" true
    "false" false
    nil))

;; java.net.URLEncoder/URLDecoder with UTF-8 (#327), as io.pedestal.http.route
;; encodes and decodes query parts. Both follow the JDK algorithms over the
;; string's UTF-16 units; the decoder replaces malformed UTF-8 as
;; `new String(bytes, UTF_8)` does. Byte and code-unit bounds are decimal, as
;; the native reader has no hex literals: 128..191 are continuation bytes,
;; 55296..57343 the surrogates (55296..56319 high, 56320..57343 low).

(defn- url-between?
  "Whether integer `x` lies in [`low`, `high`]; native `<=` takes two arguments."
  [low x high]
  (and (<= low x) (<= x high)))

(defn- utf-8-name?
  "Whether `charset-name` is a string naming UTF-8: `UTF-8` or `UTF8`, any case."
  [charset-name]
  (and (string? charset-name)
       (contains? #{"utf-8" "utf8"} (__cljn-str-lower charset-name))))

;; The only native Charset (#452): a `sun.nio.cs.UTF_8` host object whose slot 0
;; is its canonical name, shared as the JVM shares its instance.
(def ^:private utf-8-charset
  "The shared UTF-8 Charset host object."
  (__cljn-host-object 'sun.nio.cs.UTF_8 ["UTF-8"]))

(defn- utf-8-charset?
  "Whether `charset` is UTF-8: a name accepted by `utf-8-name?` or the Charset
  value of `Charset/forName`."
  [charset]
  (or (utf-8-name? charset)
      (= 'sun.nio.cs.UTF_8 (__cljn-host-object-class charset))))

(defn __cljn-host-Charset-forName-1
  "`(Charset/forName charset-name)`: the UTF-8 Charset for `UTF-8` or `UTF8` in
  any case, whose `str` is `UTF-8`. Any other name throws UnsupportedCharsetException with
  the name as message, where the JVM supports every installed charset and throws
  IllegalCharsetNameException for a malformed name; nil throws
  IllegalArgumentException `Null charset name`."
  [charset-name]
  (cond
    (utf-8-name? charset-name) utf-8-charset
    (string? charset-name)
    (throw (host-throwable 'java.nio.charset.UnsupportedCharsetException charset-name nil nil))
    (nil? charset-name)
    (throw (host-throwable 'java.lang.IllegalArgumentException "Null charset name" nil nil))
    :else (host-unsupported "forName" charset-name)))

(defn- url-utf-8!
  "Throws `:unsupported-host-call` for `member` unless `charset` is UTF-8, by name
  (`UTF-8` or `UTF8`, any case) or as the Charset of `Charset/forName`; the JVM
  supports every installed charset."
  [member charset]
  (when-not (utf-8-charset? charset)
    (host-unsupported member charset)))

(def ^:private url-hex-digits
  "Uppercase hex digits of URLEncoder's `%XX` escapes."
  [\0 \1 \2 \3 \4 \5 \6 \7 \8 \9 \A \B \C \D \E \F])

(defn- url-unreserved?
  "Whether char `c` is left unencoded by URLEncoder: ASCII letters, digits and
  `.-*_`."
  [c]
  (let [u (int c)]
    (or (url-between? 97 u 122)
        (url-between? 65 u 90)
        (url-between? 48 u 57)
        (contains? #{\. \- \* \_} c))))

(defn- url-append-escaped!
  "Appends each byte (0..255) of `bs` to StringBuilder `sb` as `%XX`."
  [sb bs]
  (doseq [b bs]
    (let [high (quot b 16)]
      (.append sb \%)
      (.append sb (nth url-hex-digits high))
      (.append sb (nth url-hex-digits (- b (* 16 high)))))))

(defn- url-encode-step!
  "Appends the encoding of the UTF-16 unit at index `i` of `units` (a surrogate
  pair counts as one character) to `sb` and returns the next index. A lone
  surrogate encodes as `%3F`, as the JVM's replacement `?`."
  [sb units i]
  (let [c (nth units i)
        u (int c)
        low (get units (inc i))]
    (cond
      (url-unreserved? c) (do (.append sb c) (inc i))
      (= c \space) (do (.append sb \+) (inc i))
      (and (url-between? 55296 u 56319) low (url-between? 56320 (int low) 57343))
      (do (url-append-escaped! sb (bytes->vec (bytes (str c low)))) (+ i 2))
      (url-between? 55296 u 57343) (do (.append sb "%3F") (inc i))
      :else (do (url-append-escaped! sb (bytes->vec (bytes (str c)))) (inc i)))))

(defn __cljn-host-URLEncoder-encode-2
  "`(URLEncoder/encode s charset)`: `s` in application/x-www-form-urlencoded form:
  ASCII letters, digits and `.-*_` unchanged, space as `+`, every other
  character as `%XX` of its UTF-8 bytes (uppercase hex). Eager, O(n). Only UTF-8
  is supported; another charset throws `:unsupported-host-call`."
  [s charset]
  (url-utf-8! "encode" charset)
  (let [units (vec s)
        n (count units)
        sb (StringBuilder.)]
    (loop [i 0]
      (if (< i n)
        (recur (url-encode-step! sb units i))
        (.toString sb)))))

(defn- url-decoder-error
  "An IllegalArgumentException with message `URLDecoder: ` and `detail`."
  [detail]
  (host-throwable 'java.lang.IllegalArgumentException (str "URLDecoder: " detail) nil nil))

(defn- url-hex-value
  "The value of ASCII hex digit char `c`, or nil. Unlike the JVM's
  Character/digit, non-ASCII digits are not accepted."
  [c]
  (let [u (int c)]
    (cond
      (url-between? 48 u 57) (- u 48)
      (url-between? 65 u 70) (- u 55)
      (url-between? 97 u 102) (- u 87)
      :else nil)))

(defn- url-escape-byte
  "The byte of the escape whose two characters start at index `j` of `units`,
  parsed as `Integer/parseInt` with radix 16 does (a leading `+` or `-` is a
  sign). Throws URLDecoder's IllegalArgumentException for a non-hex character
  (with the JVM's NumberFormatException text) or a negative value."
  [units j]
  (let [c0 (nth units j)
        c1 (nth units (inc j))
        illegal (fn [k] (url-decoder-error
                         (str "Illegal hex characters in escape (%) pattern - Error at index "
                              k " in: \"" c0 c1 "\"")))
        signed (< (int c0) 48)]
    (when (and signed (not (contains? #{\+ \-} c0))) (throw (illegal 0)))
    (when-not (or signed (url-hex-value c0)) (throw (illegal 0)))
    (when-not (url-hex-value c1) (throw (illegal 1)))
    (let [low (url-hex-value c1)
          v (cond (= c0 \-) (- low) signed low :else (+ (* 16 (url-hex-value c0)) low))]
      (when (neg? v)
        (throw (url-decoder-error "Illegal hex characters in escape (%) pattern - negative value")))
      v)))

(def ^:private utf8-replacement
  "UTF-8 bytes of U+FFFD, which URLDecoder substitutes for a malformed sequence."
  [239 191 189])

(defn- utf8-continuation?
  "Whether byte `b` (nil at the end of input) is a UTF-8 continuation byte."
  [b]
  (and b (url-between? 128 b 191)))

(defn- utf8-step-2
  "The [bytes next-index] step for 2-byte lead `b1` at index `i` of `bs`."
  [bs i b1]
  (let [b2 (get bs (inc i))]
    (cond
      (nil? b2) [utf8-replacement nil]
      (utf8-continuation? b2) [[b1 b2] (+ i 2)]
      :else [utf8-replacement (inc i)])))

(defn- utf8-step-3
  "The [bytes next-index] step for 3-byte lead `b1` at index `i` of `bs`; an
  overlong form, a bad continuation or a surrogate is replaced as the JDK does."
  [bs i b1]
  (let [b2 (get bs (inc i))
        b3 (get bs (+ i 2))
        bad2 (or (not (utf8-continuation? b2)) (and (= b1 224) (< b2 160)))]
    (cond
      (nil? b3) [utf8-replacement (when (and b2 bad2) (inc i))]
      (or bad2 (not (utf8-continuation? b3))) [utf8-replacement (+ i (if bad2 1 2))]
      (and (= b1 237) (>= b2 160)) [utf8-replacement (+ i 3)]
      :else [[b1 b2 b3] (+ i 3)])))

(defn- utf8-bad-second-of-4?
  "Whether `b2` cannot follow 4-byte lead `b1` (out of range or not a
  continuation byte)."
  [b1 b2]
  (or (not (utf8-continuation? b2))
      (and (= b1 240) (< b2 144))
      (and (= b1 244) (> b2 143))))

(defn- utf8-step-4
  "The [bytes next-index] step for 4-byte lead `b1` (240..247) at index `i` of
  `bs`, following the JDK's replacement lengths."
  [bs i b1]
  (let [[b2 b3 b4] (map #(get bs (+ i %)) [1 2 3])
        bad2 (or (> b1 244) (utf8-bad-second-of-4? b1 b2))]
    (cond
      (and b4 (or bad2 (not (utf8-continuation? b3)) (not (utf8-continuation? b4))))
      [utf8-replacement (+ i (cond bad2 1 (utf8-continuation? b3) 3 :else 2))]
      b4 [[b1 b2 b3 b4] (+ i 4)]
      (and b2 bad2) [utf8-replacement (inc i)]
      (and b3 (not (utf8-continuation? b3))) [utf8-replacement (+ i 2)]
      :else [utf8-replacement nil])))

(defn- utf8-step
  "Decodes the sequence at index `i` of byte vector `bs` as `new String(bytes,
  UTF_8)` does: returns [valid-utf8-bytes next-index], with U+FFFD for a
  malformed sequence and a nil index when decoding stops at a truncated end."
  [bs i]
  (let [b1 (nth bs i)]
    (cond
      (< b1 128) [[b1] (inc i)]
      (url-between? 194 b1 223) (utf8-step-2 bs i b1)
      (url-between? 224 b1 239) (utf8-step-3 bs i b1)
      (url-between? 240 b1 247) (utf8-step-4 bs i b1)
      :else [utf8-replacement (inc i)])))

(defn- utf8-decode-replacing
  "The string of byte vector `bs` (0..255), malformed UTF-8 replaced by U+FFFD."
  [bs]
  (loop [i 0
         out []]
    (if (and i (< i (count bs)))
      (let [[piece next-index] (utf8-step bs i)]
        (recur next-index (into out piece)))
      (bytes->string (bytes-of-vec out)))))

(defn- url-decode-run!
  "Decodes the run of `%XX` escapes starting at index `i` of `units`, appends its
  UTF-8 text to `sb` and returns the index after it. Throws IllegalArgumentException
  for an escape with fewer than two characters left."
  [sb units i]
  (let [n (count units)]
    (loop [i i
           bs []]
      (cond
        (and (< (+ i 2) n) (= \% (nth units i)))
        (recur (+ i 3) (conj bs (url-escape-byte units (inc i))))
        (and (< i n) (= \% (nth units i)))
        (throw (url-decoder-error "Incomplete trailing escape (%) pattern"))
        :else (do (.append sb (utf8-decode-replacing bs)) i)))))

(defn __cljn-host-URLDecoder-decode-2
  "`(URLDecoder/decode s charset)`: `s` decoded from application/x-www-form-urlencoded
  form: `+` as space and each run of `%XX` escapes as UTF-8, malformed bytes
  replaced by U+FFFD. An illegal or incomplete escape throws IllegalArgumentException
  with the JVM's message. Eager, O(n). Only UTF-8 is supported; another charset
  throws `:unsupported-host-call`."
  [s charset]
  (url-utf-8! "decode" charset)
  (let [units (vec s)
        n (count units)
        sb (StringBuilder.)]
    (loop [i 0]
      (if (< i n)
        (let [c (nth units i)]
          (cond
            (= c \+) (do (.append sb \space) (recur (inc i)))
            (= c \%) (recur (url-decode-run! sb units i))
            :else (do (.append sb c) (recur (inc i)))))
        (.toString sb)))))

(def ^:private character-digit-blocks
  ;; JDK 21 Character.isDigit: the zero code point of each non-ASCII Nd block.
  [1632 1776 1984 2406 2534 2662 2790 2918 3046 3174 3302 3430 3558 3664
   3792 3872 4160 4240 6112 6160 6470 6608 6784 6800 6992 7088 7232 7248
   42528 43216 43264 43472 43504 43600 44016 65296 66720 68912 69734 69872
   69942 70096 70384 70736 70864 71248 71360 71472 71904 72016 72784 73040
   73120 73552 92768 92864 93008 120782 120792 120802 120812 120822 123200
   123632 124144 125264 130032])

(def ^:private character-whitespace
  ;; JDK 21 Character.isWhitespace excludes nonbreaking spaces.
  #{9 10 11 12 13 28 29 30 31 32 5760 8192 8193 8194 8195 8196 8197 8198
    8200 8201 8202 8232 8233 8287 12288})

(defn- character-codepoint
  "Accepts the char or signed 32-bit integer input of a Character predicate.
  Other values throw the Native unsupported-host-call exception."
  [member value]
  (cond
    (char? value) (int value)
    (and (integer? value) (<= -2147483648 value 2147483647)) (int value)
    :else (host-unsupported member value)))

(defn- character-decimal-digit
  "Returns the decimal digit value of codepoint, or nil, using JDK 21 blocks."
  [codepoint]
  (if (< codepoint 128)
    (when (<= 48 codepoint 57) (- codepoint 48))
    (some (fn [start]
            (let [digit (- codepoint start)]
              (when (<= 0 digit 9) digit)))
          character-digit-blocks)))

(defn __cljn-host-Character-MIN_RADIX
  "Returns the smallest radix accepted by Character.digit, 2."
  []
  2)

(defn __cljn-host-Character-MAX_RADIX
  "Returns the largest radix accepted by Character.digit, 36."
  []
  36)

(defn __cljn-host-Character-isWhitespace-1
  "JDK 21 Character.isWhitespace for a char or integer code point."
  [value]
  (contains? character-whitespace (character-codepoint "Character/isWhitespace" value)))

(defn __cljn-host-Character-isDigit-1
  "JDK 21 Character.isDigit for a char or integer code point."
  [value]
  (some? (character-decimal-digit (character-codepoint "Character/isDigit" value))))

(defn __cljn-host-Character-digit-2
  "Returns the decimal or alphabetic digit in radix 2..36, or -1.
  Alphabetic digits are ASCII and fullwidth Latin letters, as on JDK 21."
  [value radix]
  (let [codepoint (character-codepoint "Character/digit" value)]
    (if-not (integer? radix)
      (host-unsupported "Character/digit" radix)
      (cond
        (not (<= 2 radix 36)) -1
        (<= 0 codepoint 127) (or (radix-digit (char codepoint) radix) -1)
        :else
        (let [digit (or (character-decimal-digit codepoint)
                        (cond
                          (<= 65313 codepoint 65338) (+ 10 (- codepoint 65313))
                          (<= 65345 codepoint 65370) (+ 10 (- codepoint 65345))
                          :else radix))]
          (if (< digit radix) digit -1))))))

(defn __cljn-host-Character-valueOf-1
  "Returns the Native character for a JVM char-sized input. Other values
  throw the Native unsupported-host-call exception."
  [value]
  (if (and (char? value) (<= (int value) 65535))
    value
    (host-unsupported "Character/valueOf" value)))

(defn __cljn-host-Boolean-valueOf-1
  "`(Boolean/valueOf x)`: a boolean `x` itself; for a string, true exactly when it
  equals \"true\" ignoring case; nil is false."
  [x]
  (cond
    (boolean? x) x
    (string? x) (= "true" (__cljn-str-lower x))
    (nil? x) false
    :else (host-unsupported "valueOf" x)))

(defn __cljn-host-System-getenv-1
  "`(System/getenv variable)`: the process environment variable `variable`, or nil."
  [variable]
  (if (string? variable) (getenv variable) (host-unsupported "getenv" variable)))

(defn __cljn-host-System-getenv-0
  "`(System/getenv)`: a snapshot of the process environment as a map of strings;
  the JVM returns an unmodifiable java.util.Map."
  []
  (process-environment))

(defn __cljn-host-System-getProperty-2
  "`(System/getProperty property default)`: the native value of system property
  `property`, else `default`. Natively only `user.dir` (the working directory),
  `line.separator`, `file.separator`, `path.separator`, `os.name` and `os.arch`
  (the JVM names of the platform the runtime was built for, such as \"Linux\"
  and \"amd64\") and `java.version` (\"21\", the JDK whose behavior the
  runtime follows) are defined (#993); there is no `-D` option."
  [property default]
  (case property
    "user.dir" (process-cwd)
    "line.separator" "\n"
    "file.separator" "/"
    "path.separator" ":"
    "os.name" (nth (__cljn-process-info) 1)
    "os.arch" (nth (__cljn-process-info) 2)
    "java.version" "21"
    default))

(defn __cljn-host-System-getProperty-1
  "`(System/getProperty property)`: see `__cljn-host-System-getProperty-2`; nil
  when undefined."
  [property]
  (__cljn-host-System-getProperty-2 property nil))

(defn __cljn-host-ProcessHandle-current-0
  "`(ProcessHandle/current)` (#993): a handle on the running process whose
  `.pid` is its process id. Unlike the JVM, no other ProcessHandle member is
  provided."
  []
  (__cljn-host-object 'java.lang.ProcessHandle [(nth (__cljn-process-info) 0)]))

(defn __cljn-host-pid-0
  "`(.pid handle)`: the process id of ProcessHandle `handle`, a Long (#993).
  Other receivers throw `:unsupported-host-call`."
  [handle]
  (if (= 'java.lang.ProcessHandle (__cljn-host-object-class handle))
    (__cljn-host-object-slot handle 0)
    (host-unsupported "pid" handle)))

(defn __cljn-host-System-console-0
  "`(System/console)`: nil, since the native runtime has no java.io.Console; the
  JVM also returns nil when the process is not attached to a terminal."
  []
  nil)

(defn __cljn-host-System-nanoTime-0
  "`(System/nanoTime)`: a Long count of nanoseconds, meaningful only as the
  difference of two readings, as on the JVM. `time` reads it (#999). Unlike the
  JVM's monotonic clock, it reads the calendar clock, so a clock step shifts a
  measured interval."
  []
  (__cljn-process-control 2 0 0))

(defn __cljn-host-System-currentTimeMillis-0
  "`(System/currentTimeMillis)`: the Long milliseconds since the Unix epoch on
  the calendar clock (#606)."
  []
  (__cljn-process-control 3 0 0))

(defn __cljn-host-System-exit-1
  "`(System/exit status)`: ends the process with int `status`, without running
  `finally` blocks or the code after the call, as on the JVM (#606). Output
  already written to standard output and error is flushed first, where the
  JVM drops the unflushed buffer of `*out*`. A status outside the int range
  throws, as `int` does. Never returns."
  [status]
  (__cljn-process-control 0 (int status) 0))

(defn- sleep-argument!
  "Throws IllegalArgumentException with `message` unless `valid?` holds."
  [valid? message]
  (when-not valid?
    (throw (host-throwable 'java.lang.IllegalArgumentException message nil nil))))

(defn __cljn-host-Thread-sleep-1
  "`(Thread/sleep millis)`: suspends the program for at least `millis`
  milliseconds and returns nil (#606). The runtime is single-threaded, so
  nothing else runs meanwhile. A negative `millis` throws
  IllegalArgumentException `timeout value is negative`, as on the JVM."
  [millis]
  (sleep-argument! (>= millis 0) "timeout value is negative")
  (__cljn-process-control 1 (long millis) 0))

(defn __cljn-host-Thread-sleep-2
  "`(Thread/sleep millis nanos)`: as the one-argument form, for `millis` plus
  `nanos` nanoseconds, rounded up to a whole millisecond (#606). `nanos`
  outside 0..999999 throws IllegalArgumentException `nanosecond timeout value
  out of range`, as on the JVM."
  [millis nanos]
  (sleep-argument! (>= millis 0) "timeout value is negative")
  (sleep-argument! (<= 0 nanos 999999) "nanosecond timeout value out of range")
  (__cljn-process-control 1 (if (pos? nanos) (inc (long millis)) (long millis)) 0))

;; java.lang.Object, java.lang.Class and java.lang.Thread (#358). Class values
;; are class name symbols; the runtime's single thread is a host object whose
;; slots hold its toString text and its name.

(defn __cljn-host-new-Object-0
  "Returns a fresh identity-bearing java.lang.Object, suitable as a sentinel.
  Native text uses the class name without the JVM's identity hash suffix."
  []
  (__cljn-host-object 'java.lang.Object []))

(defn __cljn-host-getClass-0
  "Eagerly returns the class name of `x`, as `class` does, for one argument.
  Native class values are names rather than JVM Class objects; nil returns nil
  instead of throwing the JVM's NullPointerException."
  [x]
  (class x))

(defn __cljn-host-isArray-0
  "`(.isArray c)`: true when class `c` is an array class, whose binary name
  starts with `[`, as the class of a native long[] or Object[] (#1130).
  Receivers other than a class value throw `:unsupported-host-call`. The class
  of a native byte[] is `java.lang.Object`, so it answers false, where the
  JVM's `[B` answers true."
  [c]
  (if (ident? c)
    (= \[ (first (name c)))
    (host-unsupported "isArray" c)))

(defn __cljn-host-getSimpleName-0
  "`(.getSimpleName c)`: the name of class `c` without its package. Receivers
  other than a class name symbol throw `:unsupported-host-call`."
  [c]
  (if (symbol? c)
    (simple-class-name (name c))
    (host-unsupported "getSimpleName" c)))

;; INVARIANT: this rooted global is the sole Thread object; every currentThread
;; call returns it, and its slots hold the display text and the name.
(def ^:private main-thread
  "The Thread object returned by `Thread/currentThread`."
  (__cljn-host-object 'java.lang.Thread ["Thread[#1,main,5,main]" "main"]))

(defn- thread?
  "Whether `x` is the native Thread."
  [x]
  (= 'java.lang.Thread (__cljn-host-object-class x)))

(defn __cljn-host-getContextClassLoader-0
  "`(.getContextClassLoader thread)`: the native class loader of Thread `thread`,
  which loads no class (#367). Other receivers throw `:unsupported-host-call`."
  [t]
  (if (thread? t)
    (__cljn-host-object 'java.lang.ClassLoader [])
    (host-unsupported "getContextClassLoader" t)))

(defn __cljn-host-loadClass-1
  "`(.loadClass loader name)`: always throws ClassNotFoundException with message
  `name`, as compiled programs cannot load classes; the JVM loads the class when
  it is on the classpath."
  [loader class-name]
  (if (= 'java.lang.ClassLoader (__cljn-host-object-class loader))
    (throw (host-throwable 'java.lang.ClassNotFoundException class-name nil nil))
    (host-unsupported "loadClass" loader)))

;; INVARIANT: maps each resource name embedded by `clojure-native build
;; --resource-path` to its UTF-8 content (#409). It is empty until the build's
;; generated `__cljn-resources-init!` form runs, which precedes every
;; dependency and the entry namespace, and it never changes afterwards.
(def ^:private embedded-resources
  "Atom of the resources embedded by `--resource-path`, name to content."
  (atom {}))

(defn __cljn-resources-init!
  "Installs the map of embedded resource names to contents `resources`; called
  once by the form that `clojure-native build` generates for its declared
  `--resource-path` roots, never by user code (#409). Returns nil."
  [resources]
  (reset! embedded-resources resources)
  nil)

(defn __cljn-resource
  "The embedded resource named `resource-name` as a `java.net.URL` host object
  whose slots are the name and its content, which `slurp` returns, or nil when no
  declared root holds that name (#409). Names are relative paths with `/`
  separators, compared verbatim: unlike the JVM, a directory or a leading `/` is
  never found, and the classpath is not searched."
  [resource-name]
  (when-let [content (get @embedded-resources resource-name)]
    (__cljn-host-object 'java.net.URL [resource-name content])))

(defn __cljn-host-getMethod-2
  "`(.getMethod class name parameter-types)`: always throws
  `:unsupported-host-call`; there is no native reflection."
  [c _method-name _parameter-types]
  (host-unsupported "getMethod" c))

(defn __cljn-host-invoke-2
  "`(.invoke method target args)`: always throws `:unsupported-host-call`; there
  is no native reflection."
  [m _target _args]
  (host-unsupported "invoke" m))

(defn __cljn-host-Thread-currentThread-0
  "`(Thread/currentThread)`: the runtime's single thread, always the same object."
  []
  main-thread)

(defn- class-for-name
  "The class value that `classes`, the build's `{name class}` table, holds for
  class name string `class-name`; an unknown name throws
  ClassNotFoundException with the name, as on the JVM (#907)."
  [class-name classes]
  (if-let [c (get classes class-name)]
    c
    (throw (host-throwable 'java.lang.ClassNotFoundException class-name nil nil))))

(defn __cljn-host-Class-forName-1
  "`(Class/forName name)` (#907): the class value of the fully qualified class
  name string `name` in `classes`, the table the analyzer passes. Only the
  build's classes exist: registered host classes, value hierarchy classes,
  deftypes and records (a record gives its name keyword, as `class` does).
  Nothing is loaded; an unknown name throws ClassNotFoundException."
  [class-name classes]
  (class-for-name class-name classes))

(defn __cljn-host-Class-forName-3
  "`(Class/forName name initialize loader)` (#907): `(Class/forName name)`;
  native classes need no initialization and have no loader, so the other
  arguments are ignored."
  [class-name _initialize _loader classes]
  (class-for-name class-name classes))

(def ^:private base-loader
  "The single native stand-in for the JVM's dynamic class loader."
  (__cljn-host-object 'clojure.lang.DynamicClassLoader []))

(defn __cljn-host-RT-baseLoader-0
  "`(clojure.lang.RT/baseLoader)` (#907): an opaque
  clojure.lang.DynamicClassLoader object, always the same, for `Class/forName`.
  Native programs load no classes, so it has no members."
  []
  base-loader)

(defn- atomic-long?
  "Whether `x` is a native AtomicLong."
  [x]
  (= 'java.util.concurrent.atomic.AtomicLong (__cljn-host-object-class x)))

(defn __cljn-host-new-AtomicLong-0
  "`(AtomicLong.)`: a mutable box holding 0. `str` gives its value. The runtime is
  single-threaded, so every update is trivially atomic."
  []
  (__cljn-host-object 'java.util.concurrent.atomic.AtomicLong [0]))

(defn __cljn-host-new-AtomicLong-1
  "`(AtomicLong. n)`: a mutable box holding integer `n`."
  [n]
  (if (integer? n)
    (__cljn-host-object 'java.util.concurrent.atomic.AtomicLong [n])
    (host-unsupported "AtomicLong." n)))

(defn- atomic-value
  "The value of AtomicLong `a` for host member `member`; other receivers throw
  `:unsupported-host-call`."
  [a member]
  (if (atomic-long? a) (__cljn-host-object-slot a 0) (host-unsupported member a)))

(defn- atomic-reference?
  "Whether `x` is a native AtomicReference (#1079)."
  [x]
  (= 'java.util.concurrent.atomic.AtomicReference (__cljn-host-object-class x)))

(defn __cljn-host-new-AtomicReference-0
  "`(AtomicReference.)`: a mutable box holding nil (#1079). The runtime is
  single-threaded, so every update is trivially atomic."
  []
  (__cljn-host-object 'java.util.concurrent.atomic.AtomicReference [nil]))

(defn __cljn-host-new-AtomicReference-1
  "`(AtomicReference. x)`: a mutable box holding `x` (#1079)."
  [x]
  (__cljn-host-object 'java.util.concurrent.atomic.AtomicReference [x]))

(defn- mutable-cell?
  "Whether `x` is a native com.rpl.specter.MutableCell (#1299)."
  [x]
  (= 'com.rpl.specter.MutableCell (__cljn-host-object-class x)))

(defn __cljn-host-new-MutableCell-1
  "`(MutableCell. x)`: specter's mutable box holding `x` (#1299), a host
  object whose slot 0 is the value, like AtomicReference's."
  [x]
  (__cljn-host-object 'com.rpl.specter.MutableCell [x]))

(defn- atomic-cell-value
  "The value of AtomicLong, AtomicReference or specter MutableCell `a` for host
  member `member`; other receivers throw `:unsupported-host-call`."
  [a member]
  (if (or (atomic-reference? a) (mutable-cell? a))
    (__cljn-host-object-slot a 0)
    (atomic-value a member)))

;; -- Emulated ThreadLocal (#899) ----------------------------------------------
;; java.lang.ThreadLocal behind `build --emulated-jdk-classes` (#893). The
;; runtime has one thread, so a ThreadLocal is a cell: a host object with slots
;; `[supplier value set?]`, whose first `.get` without a value calls the
;; supplier once. `(proxy [ThreadLocal] [] (initialValue [] ...))` expands to
;; `ThreadLocal/withInitial` in the analyzer.

(defn- thread-local?
  "Whether `x` is a ThreadLocal host object."
  [x]
  (= 'java.lang.ThreadLocal (__cljn-host-object-class x)))

(defn __cljn-host-new-ThreadLocal-0
  "`(ThreadLocal.)`: a cell whose initial value is nil."
  []
  (__cljn-host-object 'java.lang.ThreadLocal [(fn [] nil) nil false]))

(defn __cljn-host-ThreadLocal-withInitial-1
  "`(ThreadLocal/withInitial supplier)`: a cell whose initial value is the result
  of calling `supplier`, a function of no arguments, at the first `.get` without
  a value. A `supplier` that is not a function throws `:unsupported-host-call`."
  [supplier]
  (if (fn? supplier)
    (__cljn-host-object 'java.lang.ThreadLocal [supplier nil false])
    (host-unsupported "withInitial" supplier)))

(defn- thread-local-get
  "The value of ThreadLocal `cell`, calling its supplier once when it has none."
  [cell]
  (if (__cljn-host-object-slot cell 2)
    (__cljn-host-object-slot cell 1)
    (let [value ((__cljn-host-object-slot cell 0))]
      (__cljn-host-object-set! cell 1 value)
      (__cljn-host-object-set! cell 2 true)
      value)))

(declare seq-iterator?)

(defn __cljn-host-remove-0
  "Clears a ThreadLocal value, or throws UnsupportedOperationException for
  a read-only SeqIterator."
  [cell]
  (if (seq-iterator? cell)
    (throw (host-throwable 'java.lang.UnsupportedOperationException nil nil nil))
    (do
      (when-not (thread-local? cell) (host-unsupported "remove" cell))
      (__cljn-host-object-set! cell 1 nil)
      (__cljn-host-object-set! cell 2 false)
      nil)))

(defn __cljn-host-get-0
  "`(.get a)`: the value of AtomicLong, AtomicReference (#1079) or specter
  MutableCell (#1299) `a`, or of ThreadLocal `a` (#899), whose supplier runs
  at the first `.get` without a value."
  [a]
  (if (thread-local? a)
    (thread-local-get a)
    (atomic-cell-value a "get")))

(defn __cljn-host-set-1
  "`(.set a n)`: stores `n` in AtomicLong, AtomicReference (#1079), specter
  MutableCell (#1299) or ThreadLocal `a` (#899); returns nil, as the JVM's
  void."
  [a n]
  (if (thread-local? a)
    (do (__cljn-host-object-set! a 1 n)
        (__cljn-host-object-set! a 2 true))
    (do (atomic-cell-value a "set")
        (__cljn-host-object-set! a 0 n)))
  nil)

(defn __cljn-host-incrementAndGet-0
  "`(.incrementAndGet a)`: adds one to AtomicLong `a` and returns the new value."
  [a]
  (__cljn-host-object-set! a 0 (inc (atomic-value a "incrementAndGet"))))

(defn __cljn-host-decrementAndGet-0
  "`(.decrementAndGet a)`: subtracts one from AtomicLong `a` and returns the new
  value."
  [a]
  (__cljn-host-object-set! a 0 (dec (atomic-value a "decrementAndGet"))))

(defn __cljn-host-getAndIncrement-0
  "`(.getAndIncrement a)`: adds one to AtomicLong `a` and returns the old value."
  [a]
  (let [old (atomic-value a "getAndIncrement")]
    (__cljn-host-object-set! a 0 (inc old))
    old))

(defn __cljn-host-addAndGet-1
  "`(.addAndGet a n)`: adds `n` to AtomicLong `a` and returns the new value."
  [a n]
  (__cljn-host-object-set! a 0 (+ (atomic-value a "addAndGet") n)))

(defn __cljn-host-getAndSet-1
  "`(.getAndSet a n)`: stores `n` in AtomicLong or AtomicReference `a` and
  returns the old value."
  [a n]
  (let [old (atomic-cell-value a "getAndSet")]
    (__cljn-host-object-set! a 0 n)
    old))

(defn __cljn-host-compareAndSet-2
  "`(.compareAndSet a expected n)`: stores `n` in AtomicLong `a` and returns true
  when its value equals `expected`, or in AtomicReference `a` when its value is
  `expected` itself, as the JVM's `==` (#1079); otherwise returns false."
  [a expected n]
  (let [current (atomic-cell-value a "compareAndSet")]
    (if (if (atomic-reference? a) (identical? expected current) (= expected current))
      (do (__cljn-host-object-set! a 0 n) true)
      false)))

;; clojure.lang.SeqIterator (#1079) is a host object whose slot 0 holds the
;; seq of the items not yet returned, nil at the end.

(defn- seq-iterator?
  "Whether `x` is a native clojure.lang.SeqIterator."
  [x]
  (= 'clojure.lang.SeqIterator (__cljn-host-object-class x)))

(defn __cljn-host-__methodImplCache-0
  "`(.__methodImplCache f)`: nil for every function (#1345), since native
  protocol dispatch keeps no method cache in the function, so two functions
  always share it, as schema.macros checks. Another receiver throws
  `:unsupported-host-call`."
  [f]
  (if (fn? f) nil (host-unsupported "__methodImplCache" f)))

(defn __cljn-host-__methodImplCache-1
  "`(set! (.__methodImplCache f) cache)`: returns `cache` and stores nothing
  (#1345), since a native function keeps no method cache; the JVM stores it
  in the function's field. Another receiver throws `:unsupported-host-call`."
  [f cache]
  (if (fn? f) cache (host-unsupported "__methodImplCache" f)))

(defn- multi-id
  "The number of multimethod `f`, as program initialization records it
  (#1347); another value throws `:unsupported-host-call` naming `member`."
  [member f]
  (or (__cljn-multi-id f) (host-unsupported member f)))

(defn __cljn-host-getMethod-1
  "`(.getMethod mm dv)`: the method a call of multimethod `mm` would run for
  dispatch value `dv`, as `get-method` chooses it, or nil (#1347). Unlike
  `get-method`, `mm` may be any value naming a top-level `defmulti` at run
  time, such as a Var's value. Another receiver throws `:unsupported-host-call`."
  [mm dv]
  (__cljn-multi-method (multi-id "getMethod" mm) dv))

(defn __cljn-host-dispatchFn-0
  "`(.dispatchFn mm)`: the dispatch function of multimethod `mm` (#1347). A
  keyword or other callable value is returned as the function that calls it,
  not as itself. Another receiver throws `:unsupported-host-call`."
  [mm]
  (__cljn-multi-dispatch-fn (multi-id "dispatchFn" mm)))

(defn __cljn-host-new-SeqIterator-1
  "`(clojure.lang.SeqIterator. s)`: an iterator over the items of `s`; reading
  its seq realizes the first item of a lazy one."
  [s]
  (__cljn-host-object 'clojure.lang.SeqIterator [(seq s)]))

(defn __cljn-host-hasNext-0
  "`(.hasNext it)`: whether SeqIterator `it` has items left."
  [it]
  (if (seq-iterator? it)
    (some? (__cljn-host-object-slot it 0))
    (host-unsupported "hasNext" it)))

(defn __cljn-host-next-0
  "`(.next it)`: the next item of SeqIterator `it`, which it then passes; at
  the end it throws java.util.NoSuchElementException, as the JVM does."
  [it]
  (when-not (seq-iterator? it) (host-unsupported "next" it))
  (let [s (__cljn-host-object-slot it 0)]
    (when (nil? s)
      (throw (host-throwable 'java.util.NoSuchElementException nil nil nil)))
    (__cljn-host-object-set! it 0 (next s))
    (first s)))

(defn iterator-seq
  "Returns a memoized, lazy sequence over iterator `it`, or nil if exhausted.
  Realizes one item at a time."
  [it]
  (when (__cljn-host-hasNext-0 it)
    (lazy-seq (cons (__cljn-host-next-0 it) (iterator-seq it)))))

(defn map-entry?
  "Returns true when `x` is a map entry: an entry that a map's `seq`, `first`,
  `find`, `reduce` or `(MapEntry. k v)` produced, as `instance?` of
  java.util.Map$Entry, clojure.lang.IMapEntry and clojure.lang.MapEntry tests
  (#1079, #1116). A two-item vector literal is not one, nor is the vector that
  `conj`, `assoc`, `pop` or `with-meta` makes from an entry, as on the JVM."
  [x]
  (= 1027 (__cljn-type-key x)))

;; clojure.lang.PersistentQueue (#363) is a host object whose slot 0 holds its
;; items as a persistent vector, front first. The runtime's conj, count, empty?,
;; first and rest read that vector, so seq, reduce and into work unchanged.
;; INVARIANT: this rooted global is the only empty queue built here; pop of a
;; one-item queue builds a new empty queue, as `=` on queues is not provided.
(def ^:private empty-queue
  "The empty PersistentQueue, `PersistentQueue/EMPTY`."
  (__cljn-host-object 'clojure.lang.PersistentQueue [[]]))

(defn __cljn-host-PersistentQueue-EMPTY
  "`PersistentQueue/EMPTY`: the empty FIFO queue; `conj` adds at the back, `peek`
  and `pop` work at the front."
  []
  empty-queue)

(defn- queue?
  "Whether `x` is a native PersistentQueue."
  [x]
  (= 'clojure.lang.PersistentQueue (__cljn-host-object-class x)))

(defn- illegal-state
  "Throws IllegalStateException with `message`."
  [message]
  (throw (host-throwable 'java.lang.IllegalStateException message nil nil)))

(defn peek
  "Returns the item `pop` would remove: the last item of a vector, the first of a
  list, seq or PersistentQueue, and nil for nil or an empty collection. Constant
  time for vectors and queues."
  [coll]
  (cond
    (nil? coll) nil
    (vector? coll) (when (pos? (count coll)) (nth coll (dec (count coll))))
    :else (first coll)))

(defn- pop-vector
  "Vector `v` without its last item; throws IllegalStateException when empty."
  [v]
  (if (zero? (count v))
    (illegal-state "Can't pop empty vector")
    (with-meta (subvec v 0 (dec (count v))) (meta v))))

(defn- pop-queue
  "PersistentQueue `q` without its front item; an empty queue is returned as is."
  [q]
  (let [items (__cljn-host-object-slot q 0)]
    (if (zero? (count items))
      q
      (__cljn-host-object 'clojure.lang.PersistentQueue [(subvec items 1)]))))

(defn pop
  "Returns `coll` without the item `peek` returns: a vector without its last item,
  a list without its first and a PersistentQueue without its front; nil for nil.
  An empty vector or list throws IllegalStateException; an empty queue is
  returned unchanged. Eager: vectors and queues are copied in linear time, where
  the JVM shares structure in constant time. Other collections are popped as
  lists, where the JVM throws ClassCastException."
  [coll]
  (cond
    (nil? coll) nil
    (vector? coll) (pop-vector coll)
    (queue? coll) (pop-queue coll)
    (empty? coll) (illegal-state "Can't pop empty list")
    :else (rest coll)))

;; Var objects (#366): a host object of class clojure.lang.Var whose slots hold
;; its qualified name, getter, optional setter and active binding flag.
;; INVARIANT: var-table holds the one Var of each qualified name, so `(var x)`
;; is identical each time and Var map keys compare by identity; it only grows,
;; bounded by the program's `var` forms.
(def ^:private var-table
  "Atom of the interned Vars, qualified symbol to Var."
  (atom {}))

(defn __cljn-unbound-var
  "Returns the marker for a declared Var with no root. The slot holds its
  qualified symbol, and the marker is distinct from a nil root."
  [sym]
  (__cljn-host-object 'clojure.lang.Var$Unbound [sym]))

(defn __cljn-var
  "Returns the interned Var of qualified symbol `sym`, creating it on first use
  with `getter`, a function of no arguments returning the var's value, and
  `setter`, a function of one argument storing it (nil for a `defn`). `(var x)`
  lowers to this call; there is no `intern` natively."
  [sym getter setter]
  (or (get (deref var-table) sym)
      (let [v (__cljn-host-object 'clojure.lang.Var [sym getter setter false])]
        (swap! var-table assoc sym v)
        v)))

(defn __cljn-macro-var
  "Internal: `(var m)` and `(resolve 'm)` of `clojure.core` macro `m` (#1301),
  and `(var m)` of a user macro (#1308), with `sym` its qualified symbol: the
  interned Var, whose metadata holds
  `:macro true`. A compiled program has no macro functions, so its setter slot
  holds `:macro` instead of a function and deref throws ex-info
  `:kind :unsupported`, where the JVM returns the macro's function."
  [sym]
  (__cljn-var sym
              #(throw (ex-info (str "a Var da macro " sym " não tem valor em código compilado")
                               {:kind :unsupported :var sym}))
              :macro))

(defn __cljn-local-var
  "Returns a fresh anonymous Var for `with-local-vars` (#904), unbound until a
  binding or `alter-var-root` stores a value. Its getter and setter share one
  cell, as compiled global Vars do, so `alter-var-root` during an active
  binding changes that binding, where the JVM changes the root."
  []
  (let [cell (atom (__cljn-unbound-var nil))]
    (__cljn-host-object 'clojure.lang.Var
                        [nil (fn [] (deref cell)) (fn [x] (reset! cell x)) false])))

(defn- java-array-call
  "Calls static method `member` of Java class `cls` with the items of `args`
  through the JVM bridge, for the functions that build Java arrays (#597).
  Without `--jvm-interop` it throws the `:unsupported` `ex-info` of function
  `fname`, with `data`, since compiled programs have no native Java arrays."
  [fname data cls member args]
  (try (__cljn-jvm 2 cls (into [member] args))
       (catch Exception e
         (if (= :jvm-interop-disabled (:kind (ex-data e)))
           (throw (ex-info (str fname " não é suportado em código nativo: não há arrays Java")
                           (assoc data :kind :unsupported)))
           (throw e)))))

(defn- java-array-type
  "The array component class `c` as the bridge takes it: a Java Class handle as
  is, otherwise its name, as `String` evaluates to the symbol `java.lang.String`."
  [c]
  (if (__cljn-jvm 5 c nil) c (str c)))

(defn make-array
  "Returns a new Java array of `n` default items (nil, 0 or false) of class `c`,
  such as `String` or a Class handle, with `--jvm-interop` (#597). The array is
  a handle that `aget`, `aset`, `alength` and the sequence functions read in
  place. Without the bridge it throws `:unsupported`, with `:class` and
  `:length`: compiled programs have no native Java arrays. Only one dimension
  is supported."
  [c n]
  (java-array-call "make-array" {:class c :length n}
                   "cljn.bridge.Invoke" "newArray" [(java-array-type c) n]))

(defn- var-setter
  "The setter of Var `v`; a non-Var throws `:unsupported-host-call`, and a Var
  without one (a `defn`) throws IllegalStateException with the JVM's message."
  [v]
  (cond
    (not (var? v)) (host-unsupported "with-bindings" v)
    (fn? (__cljn-host-object-slot v 2)) (__cljn-host-object-slot v 2)
    :else (illegal-state (str "Can't dynamically bind non-dynamic var: "
                              (__cljn-host-object-slot v 0)))))

(defn- var-root-setter
  "The setter `alter-var-root` uses for Var `v`; a non-Var throws
  ClassCastException, and a `defn` Var, whose root is a compiled function,
  throws `ex-info` with `{:kind :unsupported}`."
  [v]
  (cond
    (not (var? v))
    (throw (host-throwable 'java.lang.ClassCastException
                           (str "class " (class v) " cannot be cast to class clojure.lang.Var")
                           nil nil))
    (fn? (__cljn-host-object-slot v 2)) (__cljn-host-object-slot v 2)
    :else (throw (ex-info "alter-var-root: a Var de um defn ou de uma macro não pode ser alterada nativamente"
                          {:kind :unsupported :var (__cljn-host-object-slot v 0)}))))

(defn alter-var-root
  "Sets the value of Var `v` to `(apply f @v args)` and returns it (#904). `f`
  runs once, since the runtime is single-threaded. Global `def` Vars and the
  anonymous Vars of `with-local-vars` are supported. Unlike the JVM, a Var with
  an active binding has that binding changed rather than its root, and a `defn`
  Var throws `ex-info` with `{:kind :unsupported}`."
  [v f & args]
  (let [setter (var-root-setter v)
        value (apply f (deref v) args)]
    (setter value)
    value))

(defn- set-roots!
  "Sets each Var key of map `redefs` to its value with `alter-var-root`."
  [redefs]
  (doseq [[v value] redefs]
    (alter-var-root v (constantly value))))

(defn with-redefs-fn
  "Calls `func` with no arguments while each Var key of map `binding-map` holds
  its value, and returns its result (#999). The previous values are restored
  afterwards, even when `func` or a later redefinition throws. The new values
  are visible to every caller, since the runtime is single-threaded. Each Var
  is set with `alter-var-root`, so a Var with an active binding has that binding
  changed rather than its root, and a `defn` Var throws `ex-info` with
  `{:kind :unsupported}`."
  [binding-map func]
  (let [old-values (zipmap (keys binding-map) (map deref (keys binding-map)))]
    (try
      (set-roots! binding-map)
      (func)
      (finally (set-roots! old-values)))))

(defn- check-vars
  "Throws unless every element of `vars` is a Var that can be bound."
  [vars]
  (dotimes [i (count vars)]
    (var-setter (nth vars i))))

(defn- var-bound-in-frame?
  "Whether v is a native Var with an active binding on the runtime thread."
  [v]
  (and (var? v) (__cljn-host-object-slot v 3)))

(defn bound?
  "Returns true when each native Var has a root or an active binding. A nil
  root or binding counts as bound. With no arguments returns true."
  [& vars]
  (every? (fn [v]
            (and (var? v)
                 (or (var-bound-in-frame? v)
                     (not= 'clojure.lang.Var$Unbound (__cljn-host-object-class (deref v))))))
          vars))

(defn thread-bound?
  "Returns true when every supplied Var has an active binding. An empty call
  returns true. Native Vars created for compiled globals are supported."
  [& vars]
  (every? var-bound-in-frame? vars))

(defn __cljn-set-bound-var!
  "Assigns and returns value in a Var's active binding. Throws
  IllegalStateException when the Var has no binding, preserving its root."
  [v value]
  (when-not (var-bound-in-frame? v)
    (illegal-state (str "Can't change/establish root binding of: "
                        (name (__cljn-host-object-slot v 0)) " with set")))
  ((var-setter v) value)
  value)

(defn var-get
  "Returns the value of Var `x`: its active binding, or else its root (#904)."
  [x]
  (deref x))

(defn var-set
  "Sets the active binding of Var `x` to `value` and returns `value` (#904). A
  Var without an active binding throws IllegalStateException, as on the JVM."
  [x value]
  (__cljn-set-bound-var! x value))

(defn- var-frame
  "Snapshots a Var's current value and whether it is dynamically bound."
  [v]
  [(deref v) (var-bound-in-frame? v)])

(defn- set-var-frames!
  "Installs each saved or fresh binding state in its corresponding Var."
  [vars frames]
  (dotimes [i (count vars)]
    (let [v (nth vars i)
          [value active?] (nth frames i)]
      ((var-setter v) value)
      (__cljn-host-object-set! v 3 active?))))

(defn with-bindings*
  "Calls `f` with no arguments while each Var key of map `bindings` holds its
  value, restoring the previous values when `f` returns or throws; returns the
  result of `f`. Every Var is checked before any is set. Its previous binding
  flag is restored along with the value. Natively any global
  `def` can be bound, as with `binding`, where the JVM requires `^:dynamic`; a
  `defn` Var throws IllegalStateException as a non-dynamic Var does."
  [bindings f]
  (let [vars (vec (keys bindings))
        values (vec (vals bindings))]
    (check-vars vars)
    (let [old-frames (mapv var-frame vars)
          new-frames (mapv (fn [value] [value true]) values)]
      (set-var-frames! vars new-frames)
      (try
        (f)
        (finally
          (set-var-frames! vars old-frames))))))

(defn eval
  "Always throws: compiled programs cannot evaluate forms at run time. The
  `ex-info` carries `:kind :unsupported` and the `:form`; the JVM compiles and
  runs `form` instead."
  [form]
  (throw (ex-info "eval não é suportado em código nativo: não há compilador em tempo de execução"
                  {:kind :unsupported :form form})))

;; Native slf4j provider (#367). It mirrors slf4j-simple 2.0.17, the reference
;; provider pinned in the Pedestal dependency graph: a Logger writes
;; `[main] LEVEL name - message` lines to stderr when its level reaches the
;; threshold, and the MDC adapter is slf4j-simple's no-op adapter. A Logger is a
;; host object whose slot 0 holds its name. The threshold comes from the
;; CLJN_LOG_LEVEL environment variable (trace, debug, info, warn, error or off;
;; default info), as there are no system properties or simplelogger.properties.

(def ^:private slf4j-level-names
  "Printed slf4j level names, indexed by rank."
  ["TRACE" "DEBUG" "INFO" "WARN" "ERROR"])

(defn- slf4j-rank
  "The rank of level name `text` (trace 0 to error 4, off 5), ignoring case;
  info (2) for nil or an unknown name, as slf4j-simple falls back to INFO."
  [text]
  (case (when (string? text) (__cljn-str-lower text))
    "trace" 0
    "debug" 1
    "info" 2
    "warn" 3
    "error" 4
    "off" 5
    2))

;; INVARIANT: read once, at the first level check, like slf4j-simple's
;; configuration at initialization.
(def ^:private slf4j-threshold
  "Delayed rank of the lowest level that is logged, from CLJN_LOG_LEVEL."
  (delay (slf4j-rank (getenv "CLJN_LOG_LEVEL"))))

;; INVARIANT: one Logger per name, so getLogger of an equal name is identical, as
;; slf4j's logger cache; it grows with the distinct names requested.
(def ^:private slf4j-loggers
  "Atom of the Loggers created so far, name to Logger."
  (atom {}))

(defn- slf4j-logger-name
  "The logger name of `x`: a string, or the name of a class value."
  [x]
  (cond
    (string? x) x
    (ident? x) (name x)
    :else (host-unsupported "getLogger" x)))

(defn __cljn-host-LoggerFactory-getLogger-1
  "`(LoggerFactory/getLogger name)`: the Logger named by string `name`, or by the
  name of a class value; the same object for an equal name. Other arguments
  throw `:unsupported-host-call`."
  [x]
  (let [logger-name (slf4j-logger-name x)]
    (or (get (deref slf4j-loggers) logger-name)
        (let [logger (__cljn-host-object 'org.slf4j.Logger [logger-name])]
          (swap! slf4j-loggers assoc logger-name logger)
          logger))))

(defn- slf4j-enabled?
  "Whether Logger `l` writes level rank `rank`; other receivers throw for host
  member `member`."
  [l rank member]
  (if (= 'org.slf4j.Logger (__cljn-host-object-class l))
    (>= rank (deref slf4j-threshold))
    (host-unsupported member l)))

(defn- slf4j-write!
  "Writes the line of `message` at level rank `rank` for Logger `l` to stderr,
  then the toString of Throwable `t` when non-nil; slf4j-simple prints the full
  stack trace there, and native throwables have no frames."
  [l rank message t]
  (binding [*out* *err*]
    (println (str "[main] " (nth slf4j-level-names rank) " " (__cljn-host-object-slot l 0)
                  " - " (if (nil? message) "null" message)))
    (when t (println (str t)))))

(defn- slf4j-log!
  "Logs `args`, `[message]` or `[message throwable]`, at level rank `rank` when
  Logger `l` enables it, for host member `member`; returns nil. A second
  argument that is not a Throwable (an slf4j format argument) throws
  `:unsupported-host-call`."
  [l rank member args]
  (let [[message t] args]
    (when (and (some? t) (not (throwable? t)))
      (host-unsupported member t))
    (when (slf4j-enabled? l rank member)
      (slf4j-write! l rank message t))
    nil))

(defn __cljn-host-isTraceEnabled-0
  "`(.isTraceEnabled logger)`: whether the threshold is trace."
  [l]
  (slf4j-enabled? l 0 "isTraceEnabled"))

(defn __cljn-host-isDebugEnabled-0
  "`(.isDebugEnabled logger)`: whether the threshold is debug or lower."
  [l]
  (slf4j-enabled? l 1 "isDebugEnabled"))

(defn __cljn-host-isInfoEnabled-0
  "`(.isInfoEnabled logger)`: whether the threshold is info or lower."
  [l]
  (slf4j-enabled? l 2 "isInfoEnabled"))

(defn __cljn-host-isWarnEnabled-0
  "`(.isWarnEnabled logger)`: whether the threshold is warn or lower."
  [l]
  (slf4j-enabled? l 3 "isWarnEnabled"))

(defn __cljn-host-isErrorEnabled-0
  "`(.isErrorEnabled logger)`: whether the threshold is error or lower."
  [l]
  (slf4j-enabled? l 4 "isErrorEnabled"))

(defn __cljn-host-trace-1
  "`(.trace logger message)`: logs `message` at TRACE; returns nil."
  [l message]
  (slf4j-log! l 0 "trace" [message]))

(defn __cljn-host-trace-2
  "`(.trace logger message throwable)`: logs at TRACE with `throwable`."
  [l message t]
  (slf4j-log! l 0 "trace" [message t]))

(defn __cljn-host-debug-1
  "`(.debug logger message)`: logs `message` at DEBUG; returns nil."
  [l message]
  (slf4j-log! l 1 "debug" [message]))

(defn __cljn-host-debug-2
  "`(.debug logger message throwable)`: logs at DEBUG with `throwable`."
  [l message t]
  (slf4j-log! l 1 "debug" [message t]))

(defn __cljn-host-info-1
  "`(.info logger message)`: logs `message` at INFO; returns nil."
  [l message]
  (slf4j-log! l 2 "info" [message]))

(defn __cljn-host-info-2
  "`(.info logger message throwable)`: logs at INFO with `throwable`."
  [l message t]
  (slf4j-log! l 2 "info" [message t]))

(defn __cljn-host-warn-1
  "`(.warn logger message)`: logs `message` at WARN; returns nil."
  [l message]
  (slf4j-log! l 3 "warn" [message]))

(defn __cljn-host-warn-2
  "`(.warn logger message throwable)`: logs at WARN with `throwable`."
  [l message t]
  (slf4j-log! l 3 "warn" [message t]))

(defn __cljn-host-error-1
  "`(.error logger message)`: logs `message` at ERROR; returns nil."
  [l message]
  (slf4j-log! l 4 "error" [message]))

(defn __cljn-host-error-2
  "`(.error logger message throwable)`: logs at ERROR with `throwable`."
  [l message t]
  (slf4j-log! l 4 "error" [message t]))

;; INVARIANT: the one MDC adapter, a no-op like slf4j-simple's NOPMDCAdapter;
;; io.pedestal.log only writes to it.
(def ^:private slf4j-mdc
  "The no-op MDC adapter."
  (__cljn-host-object 'org.slf4j.spi.MDCAdapter []))

(defn __cljn-host-MDC-getMDCAdapter-0
  "`(MDC/getMDCAdapter)`: the no-op MDC adapter, always the same object."
  []
  slf4j-mdc)

(defn- mdc-noop
  "Returns nil for MDC adapter `a`; other receivers throw for host member
  `member`."
  [a member]
  (when-not (= 'org.slf4j.spi.MDCAdapter (__cljn-host-object-class a))
    (host-unsupported member a)))

;; -- Emulated WeakHashMap (#1300) ---------------------------------------------
;; java.util.WeakHashMap behind `build --emulated-jdk-classes` (#893), as
;; schema.utils' class-schema registry uses it: a host object whose slot 0 is
;; a persistent map. The collector has no weak references, so keys are held
;; strongly; `Collections/synchronizedMap` returns its map, since the runtime
;; has one thread.

(defn- weak-hash-map?
  "Whether `x` is an emulated WeakHashMap or IdentityHashMap (#1345), whose
  slot 0 holds its entries."
  [x]
  (let [c (__cljn-host-object-class x)]
    (or (= 'java.util.WeakHashMap c) (= 'java.util.IdentityHashMap c))))

(defn __cljn-host-new-WeakHashMap-0
  "`(WeakHashMap.)`: an empty mutable map that holds its keys strongly."
  []
  (__cljn-host-object 'java.util.WeakHashMap [{}]))

(defn __cljn-host-new-IdentityHashMap-0
  "`(IdentityHashMap.)`: an empty mutable map, as schema.spec.core memoizes
  in one (#1345). Its keys compare with `=`, where the JVM compares them by
  identity."
  []
  (__cljn-host-object 'java.util.IdentityHashMap [{}]))

(defn __cljn-host-Collections-synchronizedMap-1
  "`(Collections/synchronizedMap m)`: `m` itself, since the runtime has one
  thread."
  [m]
  m)

(defn- weak-map-update!
  "Stores `(f entries)` in WeakHashMap `m` and returns the previous value of
  `k`, as `put` and `remove` do."
  [m k f]
  (let [entries (__cljn-host-object-slot m 0)]
    (__cljn-host-object-set! m 0 (f entries))
    (get entries k)))

(defn __cljn-host-get-1
  "`(.get m k)`: the value of `k` in WeakHashMap `m`, or nil; for the no-op
  MDC adapter, nil, as it stores nothing."
  [a k]
  (cond
    (array-list? a) (array-list-get a k)
    (weak-hash-map? a) (get (__cljn-host-object-slot a 0) k)
    :else (mdc-noop a "get")))

(defn __cljn-host-put-2
  "`(.put m k value)`: maps `k` to `value` in WeakHashMap `m` and returns
  the previous value or nil; for the no-op MDC adapter, does nothing and
  returns nil."
  [a k value]
  (if (weak-hash-map? a)
    (weak-map-update! a k #(assoc % k value))
    (mdc-noop a "put")))

(defn- array-list?
  "Whether `x` is a native java.util.ArrayList (#1345), whose slot 0 holds its
  items as a transient vector, as a native array's does."
  [x]
  (= 'java.util.ArrayList (__cljn-host-object-class x)))

(defn __cljn-host-new-ArrayList-0
  "`(ArrayList.)`: an empty mutable list (#1345) that `count`, `seq`, `nth`
  and the sequence functions read as a native array; it prints as
  `#object[java.util.ArrayList]`, where the JVM prints its items."
  []
  (__cljn-host-object 'java.util.ArrayList [(transient [])]))

(defn __cljn-host-new-ArrayList-1
  "Constructs an ArrayList from a nonnegative integer capacity or a
  collection of elements. Native storage grows as elements are added."
  [source]
  (cond
    (integer? source)
    (if (neg? source)
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "Illegal Capacity: " source) nil nil))
      (__cljn-host-new-ArrayList-0))
    (or (array-list? source) (sequential? source) (set? source))
    (__cljn-host-object 'java.util.ArrayList [(transient (vec source))])
    :else (host-unsupported "ArrayList." source)))

(defn __cljn-host-size-0
  "Returns the number of elements of a native ArrayList in O(1)."
  [coll]
  (if (array-list? coll) (count coll) (host-unsupported "size" coll)))

(defn __cljn-host-isEmpty-0
  "Tests whether a native ArrayList contains no elements in O(1)."
  [coll]
  (zero? (__cljn-host-size-0 coll)))

(defn __cljn-host-toArray-0
  "Copies a native ArrayList into a fresh Object[] in O(n)."
  [coll]
  (if (array-list? coll) (object-array coll) (host-unsupported "toArray" coll)))

(defn __cljn-host-add-1
  "`(.add l x)`: appends `x` to ArrayList `l` and returns true (#1345). Another
  receiver throws `:unsupported-host-call`. Amortized O(1)."
  [l x]
  (when-not (array-list? l) (host-unsupported "add" l))
  (__cljn-host-object-set! l 0 (conj! (__cljn-host-object-slot l 0) x))
  true)

(defn __cljn-host-iterator-0
  "Returns a read-only iterator over an ArrayList snapshot, an eduction or
  a persistent collection. Strings have no iterator on the JVM."
  [c]
  (cond
    (or (array-list? c) (eduction-object? c) (coll? c)) (__cljn-host-new-SeqIterator-1 c)
    (string? c) (throw (host-throwable 'java.lang.IllegalArgumentException
                                      "No matching field found: iterator for class java.lang.String"
                                      nil nil))
    :else (host-unsupported "iterator" c)))

(defn __cljn-host-new-LinkedList-0
  "Returns an empty mutable LinkedList with its elements in an immutable vector."
  []
  (__cljn-host-object 'java.util.LinkedList [[]]))

(defn- linked-list-index
  "Validates a LinkedList index, allowing insertion at its end. Throws
  IndexOutOfBoundsException if outside the selected range."
  [index size insert?]
  (let [i (int index)]
    (when (or (neg? i) (> i size) (and (not insert?) (= i size)))
      (throw (host-throwable 'java.lang.IndexOutOfBoundsException
                             (str "Index: " i ", Size: " size) nil nil)))
    i))

(defn- linked-list-input
  "Returns the elements of a supported native Collection, snapshotting a
  mutable LinkedList before the receiver can change."
  [source]
  (cond
    (linked-list? source) (__cljn-host-object-slot source 0)
    (or (vector? source) (seq? source) (set? source)) source
    :else (host-unsupported "addAll" source)))

(defn __cljn-host-addAll-2
  "Inserts a collection at a LinkedList index in traversal order. Returns true
  when at least one element was inserted. Copies O(size + added) elements."
  [target index source]
  (if-not (linked-list? target)
    (host-unsupported "addAll" target)
    (let [items (__cljn-host-object-slot target 0)
          i (linked-list-index index (count items) true)
          added (linked-list-input source)]
      (if (empty? added)
        false
        (do
          (__cljn-host-object-set! target 0 (into (into (subvec items 0 i) added)
                                                (subvec items i)))
          true)))))

(defn- linked-list-remove
  "Removes one element by index and returns it, copying the remaining elements."
  [target index]
  (let [items (__cljn-host-object-slot target 0)
        i (linked-list-index index (count items) false)
        value (nth items i)]
    (__cljn-host-object-set! target 0 (into (subvec items 0 i) (subvec items (inc i))))
    value))

(defn- array-list-get
  "Returns the element of a native ArrayList at the given index."
  [target index]
  (nth target (linked-list-index index (count target) false)))

(defn- array-list-set
  "Replaces an element in the private transient and returns the previous value."
  [target index value]
  (let [i (linked-list-index index (count target) false)
        old (nth target i)
        items (__cljn-host-object-slot target 0)]
    (__cljn-host-object-set! target 0 (assoc! items i value))
    old))

(defn __cljn-host-add-2
  "Inserts an item into a native ArrayList and returns nil. Copies O(n) elements."
  [target index value]
  (when-not (array-list? target) (host-unsupported "add" target))
  (let [i (linked-list-index index (count target) true)
        items (vec target)
        inserted (into (conj (subvec items 0 i) value) (subvec items i))]
    (__cljn-host-object-set! target 0 (transient inserted))
    nil))

(defn- array-list-remove
  "Removes the indexed element and returns it, copying the remaining items."
  [target index]
  (let [i (linked-list-index index (count target) false)
        items (vec target)
        value (nth items i)]
    (__cljn-host-object-set! target 0 (transient (into (subvec items 0 i) (subvec items (inc i)))))
    value))

(defn __cljn-host-remove-1
  "Removes and returns a LinkedList element by index, or the value of a
  WeakHashMap key (#1300), nil when absent. For the no-op MDC adapter, ignores
  the key and returns nil."
  [a index-or-key]
  (cond
    (array-list? a) (array-list-remove a index-or-key)
    (linked-list? a) (linked-list-remove a index-or-key)
    (weak-hash-map? a) (weak-map-update! a index-or-key #(dissoc % index-or-key))
    :else (mdc-noop a "remove")))

(defn __cljn-host-clear-0
  "Clears a native ArrayList in O(1) or ignores a clear on the no-op MDC adapter."
  [a]
  (if (array-list? a)
    (do (__cljn-host-object-set! a 0 (transient [])) nil)
    (mdc-noop a "clear")))

(defn __cljn-host-setContextMap-1
  "`(.setContextMap mdc m)`: does nothing; returns nil."
  [a _m]
  (mdc-noop a "setContextMap"))

(defn __cljn-host-getCopyOfContextMap-0
  "`(.getCopyOfContextMap mdc)`: nil, as the no-op adapter returns null."
  [a]
  (mdc-noop a "getCopyOfContextMap"))

(defn filterv
  "Eagerly returns a vector of the items of `coll` for which `(pred item)` is
  truthy, in order; nil gives an empty vector."
  [pred coll]
  (persistent! (reduce (fn [acc x] (if (pred x) (conj! acc x) acc)) (transient []) coll)))

;; INVARIANT: maps each namespace symbol to its one clojure.lang.Namespace host
;; object, so `*ns*`, `find-ns` and `the-ns` return identical objects (#901). It
;; only grows, by one entry per namespace the program reaches.
(def ^:private namespace-objects (atom {}))

(defn __cljn-namespace
  "Internal: the interned clojure.lang.Namespace object of namespace symbol `sym`
  (#901), a host object whose slot 0 is the name. Namespaces are fixed at build
  time, so this neither creates nor loads one: `find-ns` and `the-ns` check the
  build's namespace set first."
  [sym]
  (or (get (deref namespace-objects) sym)
      (let [n (__cljn-host-object 'clojure.lang.Namespace [sym])]
        (swap! namespace-objects assoc sym n)
        n)))

(defn- namespace-object?
  "Whether `x` is a clojure.lang.Namespace object."
  [x]
  (= 'clojure.lang.Namespace (__cljn-host-object-class x)))

(def ^:dynamic *ns*
  "The current namespace at run time: the Namespace of the `ns` form whose
  top-level forms are running (#1087), as `in-ns` sets it while the JVM loads a
  file, and `user` before the first one (#901). Afterwards it keeps the
  namespace of the last `ns` form run, as when `clojure.main` runs a file."
  (__cljn-namespace 'user))

(defn __cljn-enter-ns
  "Internal: makes the Namespace of symbol `sym` the root value of `*ns*` and
  returns it. The analyzer calls it for each `ns` form outside `clojure.core`
  (#1087)."
  [sym]
  (alter-var-root (var *ns*) (constantly (__cljn-namespace sym))))

(defn ns-name
  "Returns the name symbol of namespace `n`, a Namespace object (#901) or a
  symbol, which names itself."
  [n]
  (if (namespace-object? n) (__cljn-host-object-slot n 0) n))

(defn __cljn-the-ns
  "Internal: `(the-ns x)` (#901): Namespace `x` itself, or the Namespace of symbol
  `x` when the set `namespaces` of the build's namespace symbols has it. Another
  value throws java.lang.Exception `No namespace: x found`, as on the JVM."
  [x namespaces]
  (cond
    (namespace-object? x) x
    (contains? namespaces x) (__cljn-namespace x)
    :else (throw (host-throwable 'java.lang.Exception (str "No namespace: " x " found")
                                 nil nil))))

(defn- required-libs
  "The namespace symbols that libspec `spec` of a run-time `require` names: a
  symbol itself, the first symbol of a vector without `:as-alias`, or each
  `prefix.suffix` of a prefix list. Flags such as `:reload` name none."
  [spec]
  (cond
    (symbol? spec) [spec]
    (vector? spec) (if (some #{:as-alias} spec) [] (required-libs (first spec)))
    (seq? spec) (mapcat (fn [suffix]
                          (map #(symbol (str (first spec) "." %)) (required-libs suffix)))
                        (rest spec))
    :else []))

(defn __cljn-require
  "Internal: `(require spec...)` called at run time (#1288), with the libspecs
  `specs` and the set `namespaces` of the build's namespace symbols. Loads
  nothing: every namespace is compiled into the program or absent. Returns nil
  when each named namespace is in `namespaces`; otherwise throws
  java.io.FileNotFoundException with the JVM's `Could not locate ...` message,
  which adds the dashes hint when the path has an underscore.
  `:as` and `:refer` do not change the namespace at run time."
  [specs namespaces]
  (reduce (fn [_ lib]
            (when-not (contains? namespaces lib)
              (let [path (__cljn-str-replace (__cljn-str-replace (str lib) "." "/") "-" "_")]
                (throw (host-throwable
                        'java.io.FileNotFoundException
                        (str "Could not locate " path "__init.class, " path ".clj or " path
                             ".cljc on classpath."
                             (when (__cljn-str-index-of path "_" 0)
                               (str " Please check that namespaces with dashes use"
                                    " underscores in the Clojure file name.")))
                        nil nil)))))
          nil
          (mapcat required-libs specs)))

(defn- core-macro-head
  "Internal: the head symbol of list `form` when it names a member of `macros`
  unqualified or as `clojure.core/name`, else nil."
  [form macros]
  (when (seq? form)
    (let [head (first form)]
      (when (and (symbol? head)
                 (contains? #{nil "clojure.core"} (namespace head))
                 (contains? macros (symbol (name head))))
        head))))

(defn __cljn-macroexpand
  "Internal: `(macroexpand-1 form)` and `(macroexpand form)` on a form the
  build does not expand (#1297), with `macros` the set of `clojure.core` macro
  symbols. Returns `form` itself, `identical?` as on the JVM, when its head names
  no macro of `macros`. Throws ex-info with `:kind :unsupported` otherwise: a
  compiled program carries no macro expander, so a computed form or a core macro
  without a shared expander, such as `defn`, cannot be expanded at run time."
  [form macros]
  (if-let [head (core-macro-head form macros)]
    (throw (ex-info (str "macroexpand em tempo de execução não expande " head
                         ": o programa compilado não tem expansor de macros")
                    {:kind :unsupported :macro head}))
    form))

(defn __cljn-ns-aliases-of
  "Internal: `(ns-aliases n)` (#901): the map from each `require :as` alias of
  Namespace `n` to its target Namespace, read from `table`, the build's
  `{ns {alias target}}` alias symbols."
  [n table]
  (reduce-kv (fn [m short-name target] (assoc m short-name (__cljn-namespace target)))
             {}
             (get table (ns-name n) {})))

(defn alias
  "`(alias alias-sym namespace-sym)`: nil. A top-level call with quoted
  symbols, also inside a top-level `do`, `try`, `when` or `when-not`, adds
  the alias at build time for the later forms' `::alias/k` keywords and for
  `ns-aliases` (#1127). Any other call has no effect: compiled namespaces
  cannot change their aliases at run time, and the namespace is not loaded."
  [_alias-sym _namespace-sym]
  nil)

(defn __cljn-host-ns-0
  "`(.ns v)`: the Namespace of Var `v` (#902). An anonymous Var of
  `with-local-vars` has none and gives nil. Other receivers throw
  `:unsupported-host-call`."
  [v]
  (if (var? v)
    (some-> (__cljn-host-object-slot v 0) namespace symbol __cljn-namespace)
    (host-unsupported "ns" v)))

(defn __cljn-host-sym-0
  "`(.sym v)`: the simple name symbol of Var `v` (#902), or nil for an anonymous
  Var of `with-local-vars`. Other receivers throw `:unsupported-host-call`."
  [v]
  (if (var? v)
    (some-> (__cljn-host-object-slot v 0) name symbol)
    (host-unsupported "sym" v)))

(defn __cljn-host-isBound-0
  "`(.isBound v)`: whether Var `v` has a root or an active binding, as
  `bound?` (#1266). Other receivers throw `:unsupported-host-call`."
  [v]
  (if (var? v) (bound? v) (host-unsupported "isBound" v)))

(defn __cljn-host-getRawRoot-0
  "`(.getRawRoot v)`: the root of Var `v`, or its `clojure.lang.Var$Unbound`
  marker when it has none (#1266). A native Var keeps one value cell, so
  during an active `binding` this is the bound value, where the JVM returns
  the root. Other receivers throw `:unsupported-host-call`."
  [v]
  (if (var? v) (deref v) (host-unsupported "getRawRoot" v)))

(defn __cljn-host-hasRoot-0
  "`(.hasRoot v)`: whether Var `v` has a root, one that `.getRawRoot` gives
  (#1266). Other receivers throw `:unsupported-host-call`."
  [v]
  (if (var? v)
    (not= 'clojure.lang.Var$Unbound (__cljn-host-object-class (__cljn-host-getRawRoot-0 v)))
    (host-unsupported "hasRoot" v)))

(defn __cljn-host-setMacro-0
  "`(.setMacro v)`: returns nil for Var `v` (#1269). The build has already
  expanded the calls that follow a top-level `(.setMacro #'f)` as macro calls.
  Var metadata is not native (#920), so unlike the JVM the Var gains no
  `:macro` key at run time. Other receivers throw `:unsupported-host-call`."
  [v]
  (if (var? v) nil (host-unsupported "setMacro" v)))

;; Namespace mappings (#902). `table-fn` is the build's synthesized
;; `__cljn-ns-mapping-table`; see clojure-analyzer/src/ns_mappings.rs for its shape.
;; INVARIANT: namespaces are fixed at build time, so each computed mapping is
;; cached by kind and namespace symbol; the cache is bounded by the namespaces.
(def ^:private ns-mappings
  "Atom of the mapping table and of the computed `[kind ns]` mappings."
  (atom {}))

(defn- cached-mapping
  "Returns the cached mapping `k` (`[kind ns-symbol]`), computing it with
  `compute`, a function of the mapping table read once through `table-fn`."
  [k table-fn compute]
  (or (get (deref ns-mappings) k)
      (let [table (or (get (deref ns-mappings) :table) (table-fn))
            m (compute table)]
        (swap! ns-mappings merge {:table table k m})
        m)))

(defn- interns-in
  "The `{sym var}` interned definitions of namespace symbol `ns-sym` in `table`."
  [table ns-sym]
  (get-in table [:namespaces ns-sym :interns] {}))

(defn- publics-in
  "The `{sym var}` public definitions of namespace symbol `ns-sym` in `table`,
  without the compiled core's internal `__cljn` names."
  [table ns-sym]
  (let [private (get-in table [:namespaces ns-sym :private] #{})]
    (reduce-kv (fn [m sym v]
                 (if (or (contains? private sym) (.startsWith (name sym) "__cljn"))
                   m
                   (assoc m sym v)))
               {}
               (interns-in table ns-sym))))

(defn- referred-publics
  "The public vars of namespace symbol `target` in `table` that namespace
  `entry` refers wholesale: those whose `target/sym` its `:exclude` set does
  not list (#1115)."
  [table entry target]
  (let [excluded (:exclude entry #{})]
    (reduce-kv (fn [m sym v]
                 (if (contains? excluded (symbol (name target) (name sym))) m (assoc m sym v)))
               {}
               (publics-in table target))))

(defn- refers-in
  "The `{sym var}` mappings namespace symbol `ns-sym` refers in `table`: the public
  clojure.core vars, the publics of each `:refer :all`/`:use` namespace and the
  explicitly referred and renamed names that their namespace defines. The
  `:refer-clojure :exclude` names and renamed originals are left out (#1115)."
  [table ns-sym]
  (let [entry (get-in table [:namespaces ns-sym])
        wholesale (reduce (fn [m target] (merge m (referred-publics table entry target)))
                          (if (= 'clojure.core ns-sym) {} (referred-publics table entry 'clojure.core))
                          (:refer-all entry))]
    (reduce-kv (fn [m short-name target]
                 (if-let [v (get (interns-in table (symbol (namespace target)))
                                 (symbol (name target)))]
                   (assoc m short-name v)
                   m))
               wholesale
               (:refers entry))))

(defn __cljn-ns-interns-of
  "Internal: `(ns-interns n)` (#902): the map from each top-level `def`/`defn`
  name of Namespace `n`, private ones included, to its Var. Macros and the
  vars of `defprotocol`/`defmulti` are not listed."
  [n table-fn]
  (cached-mapping [:interns (ns-name n)] table-fn #(interns-in % (ns-name n))))

(defn __cljn-ns-publics-of
  "Internal: `(ns-publics n)` (#902): `ns-interns` of Namespace `n` without its
  `defn-` and `^:private` definitions."
  [n table-fn]
  (cached-mapping [:publics (ns-name n)] table-fn #(publics-in % (ns-name n))))

(defn __cljn-ns-refers-of
  "Internal: `(ns-refers n)` (#902): the Vars Namespace `n` refers from other
  namespaces. clojure.core vars are those the compiled core defines; its
  primitives, such as `inc`, are not Vars natively and are missing.
  `:refer-clojure :exclude` and `:rename` apply (#1115); a `:rename` of a name
  that a `:require` does not refer still maps it, where the JVM ignores it."
  [n table-fn]
  (cached-mapping [:refers (ns-name n)] table-fn #(refers-in % (ns-name n))))

(defn __cljn-ns-map-of
  "Internal: `(ns-map n)` (#902): every mapping of Namespace `n`: the registered
  `java.lang` classes, its `:import`ed classes and records as class values,
  then its refers and interns, a later mapping replacing an earlier one."
  [n table-fn]
  (let [ns-sym (ns-name n)]
    (cached-mapping [:map ns-sym] table-fn
                    #(merge (:java-lang %)
                            (get-in % [:namespaces ns-sym :classes])
                            (refers-in % ns-sym)
                            (interns-in % ns-sym)))))

(defn __cljn-resolve-in
  "Internal: `(ns-resolve n s)`, and `(resolve s)` with the namespace that
  the call is written in (#1115). An unqualified `s` is looked up in
  `(ns-map n)`, so it gives the namespace's own Var, a referred or renamed
  Var, a clojure.core Var or a class value; a qualified `s` names a Var of
  the namespace its prefix is an alias of in `aliases`, the alias table of
  every namespace, or of the namespace the prefix names. A name the lookup
  misses that `macros`, the map from each symbol naming a core macro there to
  that macro, holds, unqualified or with its alias resolved, gives the macro's
  Var (#1301). Returns nil otherwise, also for core primitives such as `inc`,
  which are not Vars: the build resolves a literal `'inc` before this call
  (#1355).

  The JVM's `resolve` reads `*ns*` at run time; natively, the namespace is
  fixed where the call is compiled."
  [n s table-fn aliases macros]
  (let [prefix (namespace s)
        target (when prefix (get-in aliases [(ns-name n) (symbol prefix)] (symbol prefix)))
        local (symbol (name s))]
    (or (if prefix
          (get (cached-mapping [:interns target] table-fn #(interns-in % target)) local)
          (get (__cljn-ns-map-of n table-fn) s))
        (when-let [m (get macros (if prefix (symbol (str target) (name s)) s))]
          (__cljn-macro-var (symbol "clojure.core" (name m)))))))

(defn find-var
  "Returns the interned Var named by a namespace-qualified symbol, or nil when
  the namespace exists and does not intern that name. An unqualified symbol
  or unknown namespace throws IllegalArgumentException, as on the JVM."
  [sym]
  (when-not (symbol? sym)
    (throw-cast-error (if (nil? sym)
                        "Cannot read field \"ns\" because \"nsQualifiedSym\" is null"
                        "clojure.lang.Symbol")
                      sym))
  (let [prefix (namespace sym)]
    (when-not prefix
      (throw (IllegalArgumentException. "Symbol must be namespace-qualified")))
    (let [target-ns (find-ns (symbol prefix))]
      (when-not target-ns
        (throw (IllegalArgumentException. (str "No such namespace: " prefix))))
      (get (ns-interns target-ns) (symbol (name sym))))))

(defn __cljn-class-value?
  "Internal: `(class? x)` (#902): whether `x` is a class value, a symbol such as
  `java.lang.String` that names a class, or the name keyword of a record in
  `record-classes`. Native classes are name symbols, so any unqualified dotted
  symbol whose last segment starts with an ASCII upper-case letter counts, quoted
  ones included, unlike the JVM."
  [x record-classes]
  (or (contains? record-classes x)
      (and (symbol? x)
           (nil? (namespace x))
           (some? (re-find #"\.[A-Z][^.]*$" (name x))))))

(defn __cljn-class-instance?
  "Whether `x` is a java.lang.Class, the `instance?` test of that class
  (#1349): a class value symbol, as `__cljn-class-value?` decides without the
  record classes, whose name keywords are not Classes here."
  [x]
  (__cljn-class-value? x #{}))

(defn gensym
  "Returns a fresh symbol named `prefix` (default `G__`) followed by a number
  unique within the running program.

  The numbering differs from the JVM's; only uniqueness and the prefix match."
  ([] (gensym "G__"))
  ([prefix] (symbol (str prefix (__cljn-gensym-next)))))

(defn subs
  "Returns the substring of string `s` from `start` (inclusive) to `end`
  (exclusive, default the end of `s`).

  Offsets count UTF-16 units, as on the JVM (#322); a bound inside a character
  outside the BMP keeps its surrogate half. Offsets out of range are fatal, where
  the JVM throws StringIndexOutOfBoundsException; a non-string `s` or a
  non-number offset throws the JVM's ClassCastException, or for nil its
  NullPointerException (#1063)."
  ([s start] (__cljn-str-sub s start (when (string? s) (count s))))
  ([s start end] (__cljn-str-sub s start end)))

(defn pr-str
  "Returns the `pr` form of the arguments as one string, separated by spaces.

  Eager. Strings are quoted with escapes and characters printed by name at every
  level, as on the JVM (#350); `*print-readably*` is not supported."
  ([] "")
  ([x] (with-out-str (pr x)))
  ([x & more]
   (with-out-str
     (pr x)
     (reduce (fn [_ y] (print " ") (pr y)) nil more))))

(defn print-str
  "Returns the `print` form of the arguments as one string, separated by
  spaces, without a trailing newline (#1076). Eager."
  ([] "")
  ([x & more]
   (with-out-str
     (print x)
     (reduce (fn [_ y] (print " ") (print y)) nil more))))

(defn println-str
  "Returns the `println` form of the arguments as one string, ending in a
  newline (#1076). Eager."
  [& xs]
  (str (apply print-str xs) "\n"))

(defn prn-str
  "Returns the `prn` form of the arguments as one string: `pr-str` followed by a
  newline (#1219). Eager."
  [& xs]
  (str (apply pr-str xs) "\n"))

(defn printf
  "Prints `(format fmt & args)` to `*out*` without a newline and returns nil
  (#1219). Accepts the `format` directives this runtime supports."
  [fmt & args]
  (print (apply format fmt args)))

;; print-method (#391): the native printer calls the installed hook for each
;; record and host object it formats (also inside collections) and uses the text
;; the value's method wrote to a string Writer. The :default method writes the
;; native form of the value itself, so each value is formatted once.

(declare __cljn-print-native __cljn-print-hook! string-writer writer->string
         writer? write-to)

(defmulti print-method
  "Writes the printed form of `x` to the java.io.Writer `writer`; returns nil.

  Dispatches on `(class x)`, so a record dispatches on its record name. pr, prn,
  print, println, pr-str and str call it eagerly for every record and host object
  they print, including those inside collections; the :default method writes the
  native form. Unlike the JVM, other values (numbers, strings, collections) never
  call it, and `*print-readably*`, `print-dup` and `:type` metadata dispatch are
  not supported."
  (fn [x _writer] (class x)))

(defmethod print-method :default [x writer]
  (__cljn-print-native writer x))

;; Calendars and Timestamps print as `#inst` literals, as clojure.instant prints
;; them on the JVM (#900). Native class values are symbols, so these methods do
;; not depend on the emulated JDK classes. Their constructors install the methods
;; when they make the first instance, so a program that never makes one does
;; not link the date formatter (#1277); until then, `methods` does not list them.

(def ^:private calendar-print-installed (volatile! false))

(defn- install-calendar-print!
  "Registers the GregorianCalendar print-method once; returns nil."
  []
  (when-not @calendar-print-installed
    (vreset! calendar-print-installed true)
    (defmethod print-method 'java.util.GregorianCalendar [c writer]
      (let [text (format "%1$tFT%1$tT.%1$tL%1$tz" c)
            colon-at (- (count text) 2)]
        (write-to writer (str "#inst \"" (subs text 0 colon-at) ":" (subs text colon-at) "\""))))
    nil))

(def ^:private timestamp-print-installed (volatile! false))

(defn- install-timestamp-print!
  "Registers the java.sql.Timestamp print-method once; returns nil."
  []
  (when-not @timestamp-print-installed
    (vreset! timestamp-print-installed true)
    (defmethod print-method 'java.sql.Timestamp [ts writer]
      (let [millis (inst-ms ts)
            base (__cljn-host-new-SimpleDateFormat-1 "yyyy-MM-dd'T'HH:mm:ss")]
        (__cljn-host-setTimeZone-1 base (__cljn-host-TimeZone-getTimeZone-1 "GMT"))
        (write-to writer (str "#inst \"" (__cljn-host-format-1 base millis)
                              (format ".%09d-00:00" (__cljn-host-getNanos-0 ts)) "\""))))
    nil))

(defn- print-with-method
  "Returns the text `(print-method x w)` writes to a fresh string Writer."
  [x]
  (let [w (string-writer)]
    (print-method x w)
    (writer->string w)))

(__cljn-print-hook! print-with-method)

(defmulti print-dup
  "Writes a form of `x` that the reader can evaluate back to the java.io.Writer
  `writer`; returns nil (#894).

  Dispatches on `(class x)`, like `print-method`, so a method for a record or
  host class takes precedence. The :default method writes maps and sorted sets
  as `#=(Class/create ...)`, printing map keys and values recursively, Bytes as
  `#=(java.lang.Byte. \"n\")`, and other values readably, as `pr` does. Unlike
  the JVM, `*print-dup*` is not consulted by `pr`, a map of more than eight
  entries still prints as a PersistentArrayMap (native maps report that
  class), a record prints as `pr` rather than `#ns.Name[...]` (#412), and a
  value without a JVM method also uses the :default method."
  (fn [x _writer] (class x)))

(defn- print-dup-separated
  "Writes the items of `xs` to `w` with `(f x w)`, separated by `sep`."
  [f xs sep w]
  (reduce (fn [first? x]
            (when-not first? (write-to w sep))
            (f x w)
            false)
          true
          xs)
  nil)

(defn- print-dup-entry
  "Writes map entry `e` to `w` as its key and value, both by `print-dup`."
  [e w]
  (print-dup (key e) w)
  (write-to w " ")
  (print-dup (val e) w))

(defn- print-dup-create
  "Writes map or set `x` to `w` as `#=(cls/create {k v, ...})` or
  `#=(cls/create [x ...])`."
  [cls x w]
  (write-to w (str "#=(" cls "/create "))
  (if (map? x)
    (do (write-to w "{") (print-dup-separated print-dup-entry x ", " w) (write-to w "}"))
    (do (write-to w "[") (print-dup-separated print-dup x " " w) (write-to w "]")))
  (write-to w ")"))

(defn __cljn-print-dup-default
  "Writes the shared default duplication form of x to writer."
  [x writer]
  (cond
    (record? x) (write-to writer (pr-str x))
    (and (map? x) (sorted? x)) (print-dup-create "clojure.lang.PersistentTreeMap" x writer)
    (map? x) (print-dup-create "clojure.lang.PersistentArrayMap" x writer)
    (and (set? x) (sorted? x)) (print-dup-create "clojure.lang.PersistentTreeSet" x writer)
    (__cljn-byte? x) (write-to writer (str "#=(java.lang.Byte. \"" x "\")"))
    :else (write-to writer (pr-str x))))

(defmethod print-dup :default [x writer]
  (__cljn-print-dup-default x writer))

(defn __cljn-record-field
  "`(.field r)` for a field `k` (a keyword) declared by some record of the
  program: the value of that field of record `r`. A value that is not a record
  with that field throws `ex-info` with `{:kind :unsupported-host-call}`, where
  the JVM throws IllegalArgumentException."
  [r k]
  (if (and (record? r) (contains? r k))
    (get r k)
    (host-unsupported (name k) r)))

(defn __cljn-host-name-0
  "Returns the name symbol of Namespace `x` or the declared name field of a
  record. Receivers without a name member throw."
  [x]
  (cond
    (namespace-object? x) (ns-name x)
    (record? x) (__cljn-record-field x :name)
    :else (host-unsupported "name" x)))

(defn __cljn-host-getAliases-0
  "Returns the alias mappings of Namespace `x`.
  Another receiver throws `:unsupported-host-call`."
  [x]
  (if (namespace-object? x) (ns-aliases x) (host-unsupported "getAliases" x)))

(defn __cljn-host-getMappings-0
  "Returns the symbol mappings of Namespace `x` in compiled programs.
  Another receiver throws `:unsupported-host-call`."
  [x]
  (if (namespace-object? x) (ns-map x) (host-unsupported "getMappings" x)))

(defn __cljn-host-getName-0
  "`(.getName x)`: the fully qualified name of class `x` (a class name symbol, a
  keyword for a record class), the name of Thread `x`, `main`, the name of
  slf4j Logger `x` (#367), the last name of File `x` (#431), or the name
  symbol of Namespace `x` (#1322). Other receivers
  throw `:unsupported-host-call`."
  [x]
  (cond
    (ident? x) (name x)
    (thread? x) (__cljn-host-object-slot x 1)
    (namespace-object? x) (ns-name x)
    (= 'org.slf4j.Logger (__cljn-host-object-class x)) (__cljn-host-object-slot x 0)
    (file-object? x) (file-last-name x)
    :else (host-unsupported "getName" x)))

;; Native stream primitives behind the java.io views (#413).
(declare bget byte-input? byte-input-stream byte-output? byte-output-stream close
         writable-channel? channel-write! readable-channel?
         closeable? flush-writer output-bytes read-bytes reader? string-reader
         write-bytes! __cljn-bset! valid-utf8?)

(defn- output-stream-write!
  "Writes `x` to native byte output stream `out` (#413): byte array `x` as is, an
  integer as the byte `(mod x 256)` as java.io.OutputStream.write(int) does, and
  a string or character as its UTF-8 bytes, for the OutputStreamWriter view.
  Returns nil; other arguments throw `:unsupported-host-call`."
  [out x]
  (cond
    (bytes? x) (write-bytes! out x)
    (integer? x) (write-bytes! out (bytes-of-vec [(mod x 256)]))
    (string? x) (write-to out x)
    (char? x) (write-to out (str x))
    :else (host-unsupported "write" x)))

(defn __cljn-host-write-1
  "`(.write writer x)` on a java.io.Writer: writes string `x`, or the character
  `x` given as a character or an integer code; returns nil. On a
  ByteArrayOutputStream, or an OutputStreamWriter over one, see
  `output-stream-write!` (#413): an integer is a byte there, even through the
  writer view. On a WritableByteChannel, see `channel-write!` (#422). Another receiver or argument throws `ex-info` with `{:kind
  :unsupported-host-call}`, where the JVM throws IllegalArgumentException."
  [w x]
  (cond
    (byte-output? w) (output-stream-write! w x)
    (writable-channel? w) (channel-write! w x)
    (not (writer? w)) (host-unsupported "write" w)
    (string? x) (write-to w x)
    (char? x) (write-to w (str x))
    (integer? x) (write-to w (str (char x)))
    :else (host-unsupported "write" x)))

;; java.io stream views (#413) over the native byte streams; the registry is
;; clojure-analyzer/src/host_classes/java_io.rs. A PushbackInputStream is a host
;; object with slots [underlying-stream pushed-back-bytes]. A PipedInputStream
;; (#432) is a host object with slots [connected-output source], where source is
;; nil before the first read, then a byte input stream over the bytes written to
;; the output so far, or :closed.

(defn- piped-input?
  "Whether `x` is a java.io.PipedInputStream host object."
  [x]
  (= 'java.io.PipedInputStream (__cljn-host-object-class x)))

(defn- pipe-error
  "Throws java.io.IOException with `message`, as the JVM pipe does."
  [message]
  (throw (host-throwable 'java.io.IOException message nil nil)))

(defn- piped-source!
  "The byte input stream behind PipedInputStream `in`. The first read takes the
  bytes written to the connected output so far: with one thread, the writer of
  `piped-input-stream` has finished by then, while a JVM reader would block for
  later writes. An unconnected or closed pipe throws IOException."
  [in]
  (let [out (__cljn-host-object-slot in 0)
        source (__cljn-host-object-slot in 1)]
    (cond
      (= :closed source) (pipe-error "Pipe closed")
      (some? source) source
      (nil? out) (pipe-error "Pipe not connected")
      :else (let [fresh (byte-input-stream (output-bytes out))]
              (__cljn-host-object-set! in 1 fresh)
              fresh))))

(defn- native-input
  "The native byte input stream that input stream `in` reads from."
  [in]
  (if (piped-input? in) (piped-source! in) in))

(defn- pushback-input?
  "Whether `x` is a java.io.PushbackInputStream host object."
  [x]
  (= 'java.io.PushbackInputStream (__cljn-host-object-class x)))

(defn- input-stream?
  "Whether `x` is a java.io.InputStream view: a native byte input stream, a
  PushbackInputStream or a PipedInputStream."
  [x]
  (or (byte-input? x) (pushback-input? x) (piped-input? x)))

(defn- read-byte!
  "The next byte (0..255) of input stream `in`, or -1 at its end; pushed-back
  bytes come first."
  [in]
  (if (pushback-input? in)
    (let [pushed (__cljn-host-object-slot in 1)]
      (if (seq pushed)
        (do (__cljn-host-object-set! in 1 (rest pushed)) (first pushed))
        (read-byte! (__cljn-host-object-slot in 0))))
    (let [b (read-bytes (native-input in) 1)]
      (if (zero? (count b)) -1 (bget b 0)))))

(defn- remaining-bytes!
  "A vector of the bytes (0..255) left in input stream `in`, consuming them."
  [in]
  (if (pushback-input? in)
    (let [pushed (__cljn-host-object-slot in 1)]
      (__cljn-host-object-set! in 1 nil)
      (into (vec pushed) (remaining-bytes! (__cljn-host-object-slot in 0))))
    (bytes->vec (read-bytes (native-input in) 2147483647))))

(defn __cljn-host-new-PipedInputStream-0
  "`(PipedInputStream.)`: an unconnected pipe; see `piped-source!` for how it
  reads without a second thread (#432)."
  []
  (__cljn-host-object 'java.io.PipedInputStream [nil nil]))

(defn __cljn-host-new-PipedOutputStream-0
  "`(PipedOutputStream.)`: a new native byte output stream, without the JVM's
  1024-byte pipe buffer, so writes never block (#432)."
  []
  (byte-output-stream))

(defn __cljn-host-connect-1
  "`(.connect in out)`: connects PipedInputStream `in` to output stream `out` and
  returns nil. A connected pipe throws IOException `Already connected`; other
  arguments throw `:unsupported-host-call`."
  [in out]
  (cond
    (not (and (piped-input? in) (byte-output? out))) (host-unsupported "connect" in)
    (some? (__cljn-host-object-slot in 0)) (pipe-error "Already connected")
    :else (do (__cljn-host-object-set! in 0 out) nil)))

(defn __cljn-host-getBytes-0
  "`(.getBytes s)`: the UTF-8 bytes of string `s`, the JVM default charset since
  JDK 18. Other receivers throw `:unsupported-host-call`."
  [s]
  (if (string? s) (bytes s) (host-unsupported "getBytes" s)))

(defn __cljn-host-getBytes-1
  "`(.getBytes s charset)`: see `__cljn-host-getBytes-0`; `charset` must be UTF-8,
  by name or as a Charset value (#452); other charsets throw
  `:unsupported-host-call` (#432)."
  [s charset]
  (url-utf-8! "getBytes" charset)
  (__cljn-host-getBytes-0 s))

;; -- Byte arrays, String over bytes and Base64 (ring.util.codec, #452) ------
;; A JVM byte[] is the native bytes value: `aset` mutates it in place, and
;; `aget`/`seq` read signed java.lang.Byte items while `bget` and cljn.io read
;; octets 0..255.

(defn- byte-octet
  "The octet 0..255 of the low 8 bits of number `x`, as Number.byteValue keeps."
  [x]
  (mod (int (unchecked-byte x)) 256))

(defn byte-array
  "Returns a new mutable byte array. `(byte-array size)` holds `size` zero bytes;
  `(byte-array coll)` the low 8 bits of each number of `coll`; `(byte-array size
  init)` `size` copies of number `init`, or the first `size` items of collection
  `init` followed by zeros. Eager, O(n). A negative size throws
  `:unsupported-host-call`, where the JVM throws NegativeArraySizeException."
  ([size-or-coll]
   (if (number? size-or-coll)
     (byte-array size-or-coll 0)
     (bytes-of-vec (mapv byte-octet size-or-coll))))
  ([size init]
   (let [n (int size)]
     (when (neg? n) (host-unsupported "byte-array" size))
     (bytes-of-vec
      (if (number? init)
        (vec (repeat n (byte-octet init)))
        (let [items (mapv byte-octet (take n init))]
          (into items (repeat (- n (count items)) 0))))))))

(def ^:private native-object-array-class
  "The JVM binary class name for Object[]."
  (symbol "[Ljava.lang.Object;"))

(defn- native-object-array?
  "Returns true for the native Object[] representation, without JVM interop."
  [x]
  (= native-object-array-class (__cljn-host-object-class x)))

(def ^:private native-long-array-class
  "The JVM binary class name for long[] (#1092)."
  (symbol "[J"))

(defn- native-long-array?
  "Returns true for the native long[] representation, without JVM interop."
  [x]
  (= native-long-array-class (__cljn-host-object-class x)))

(def ^:private native-char-array-class
  "The JVM binary class name for char[] (#1313)."
  (symbol "[C"))

(defn- native-char-array?
  "Returns true for the native char[] representation, whose items are chars."
  [x]
  (= native-char-array-class (__cljn-host-object-class x)))

(def ^:private native-short-array-class
  "The JVM binary class name for short[] (#1313)."
  (symbol "[S"))

(defn- native-short-array?
  "Returns true for the native short[] representation, whose items are Longs
  in -32768..32767."
  [x]
  (= native-short-array-class (__cljn-host-object-class x)))

(defn- native-array?
  "Whether `x` is a native Object[], long[], char[] or short[], whose slot 0
  holds its items."
  [x]
  (or (native-object-array? x) (native-long-array? x)
      (native-char-array? x) (native-short-array? x)))

(defn seqable?
  "Returns true when `seq` accepts `x`: nil, a persistent collection, seq or
  record, a string or StringBuilder, a native array (#1075), or an iteration.
  A Java Iterable under `--jvm-interop` is not recognized."
  [x]
  (or (nil? x) (coll? x) (string? x) (__cljn-sb? x) (native-array? x) (iteration-object? x)))

(defn- long-array-of
  "A native long[] holding vector `items`, all Longs."
  [items]
  (__cljn-host-object native-long-array-class [(transient items)]))

(defn booleans
  "Returns `xs` unchanged (#1355): the JVM casts it to boolean[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn chars
  "Returns `xs` unchanged (#1355): the JVM casts it to char[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn doubles
  "Returns `xs` unchanged (#1355): the JVM casts it to double[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn floats
  "Returns `xs` unchanged (#1355): the JVM casts it to float[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn ints
  "Returns `xs` unchanged (#1355): the JVM casts it to int[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn longs
  "Returns `xs` unchanged (#1355): the JVM casts it to long[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn shorts
  "Returns `xs` unchanged (#1355): the JVM casts it to short[] and throws
  ClassCastException for another value. Natively it checks nothing."
  [xs]
  xs)

(defn long-array
  "Returns a fixed-length, mutable native long[] (#1092). `(long-array size)`
  holds `size` zeros; `(long-array coll)` the items of `coll` as `long` coerces
  them, so doubles truncate; `(long-array size init)` `size` copies of number
  `init`, or the first `size` items of collection `init` followed by zeros.
  Eager, O(n). `aget`, `aset`, `alength`, `aclone` and the sequence functions
  read it; a `^longs` hint has no effect. A negative size throws
  `:unsupported-host-call`, where the JVM throws NegativeArraySizeException."
  ([size-or-coll]
   (if (number? size-or-coll)
     (long-array size-or-coll 0)
     (long-array-of (mapv long size-or-coll))))
  ([size init]
   (let [n (long size)]
     (when (neg? n) (host-unsupported "long-array" size))
     (long-array-of
      (if (number? init)
        (vec (repeat n (long init)))
        (let [items (mapv long (take n init))]
          (into items (repeat (- n (count items)) 0))))))))

(defn- typed-array-of
  "A native array of class symbol `cls` holding vector `items`."
  [cls items]
  (__cljn-host-object cls [(transient items)]))

(defn- typed-array
  "A native array of class symbol `cls` with `size` items: `size` copies of
  `(coerce init)` when `(fill? init)` holds, else the first `size` items of
  collection `init` coerced, followed by copies of `zero`. A negative `size`
  throws NegativeArraySizeException with the JVM's message. Eager, O(size)."
  [cls size init {:keys [fill? coerce zero]}]
  (let [n (long size)]
    (when (neg? n)
      (throw (host-throwable 'java.lang.NegativeArraySizeException (str n) nil nil)))
    (typed-array-of
     cls
     (if (fill? init)
       (vec (repeat n (coerce init)))
       (let [items (mapv coerce (take n init))]
         (into items (repeat (- n (count items)) zero)))))))

(defn char-array
  "Returns a fixed-length, mutable native char[] (#1313). `(char-array size)`
  holds `size` NUL chars; `(char-array coll)` the items of `coll`, so a string
  gives its UTF-16 units; `(char-array size init)` `size` copies of char
  `init`, or the first `size` items of collection `init` followed by NULs.
  Eager, O(n). `aget` reads chars, `aset` stores only chars, and `String.`,
  `.getChars` and the char[] `.read`/`.unread` of PushbackReader use it; a
  `^chars` hint has no effect. Items go through `char`, so a number becomes
  the char of that code, where the JVM throws ClassCastException."
  ([size-or-coll]
   (if (number? size-or-coll)
     (char-array size-or-coll (char 0))
     (typed-array-of native-char-array-class (mapv #(char %) size-or-coll))))
  ([size init]
   (typed-array native-char-array-class size init
                {:fill? #(char? %) :coerce #(char %) :zero (char 0)})))

(defn- short-item
  "The low 16 bits of number `x` as a signed value, as Number.shortValue
  keeps them."
  [x]
  (let [m (mod (long x) 65536)]
    (if (> m 32767) (- m 65536) m)))

(defn short-array
  "Returns a fixed-length, mutable native short[] (#1313). `(short-array
  size)` holds `size` zeros; `(short-array coll)` the low 16 bits of each
  number of `coll`; `(short-array size init)` `size` copies of number `init`,
  or the first `size` items of collection `init` followed by zeros. Eager,
  O(n). Items are Longs, where the JVM's are java.lang.Short; `aset` stores an
  integer in -32768..32767, as `short` returns."
  ([size-or-coll]
   (if (number? size-or-coll)
     (short-array size-or-coll 0)
     (typed-array-of native-short-array-class (mapv short-item size-or-coll))))
  ([size init]
   (typed-array native-short-array-class size init
                {:fill? #(number? %) :coerce short-item :zero 0})))

(defn- make-object-buffer
  "Builds the private transient storage of a size-based object array."
  [size]
  (when (or (neg? size) (> size 2147483647))
    (host-unsupported "object-array" size))
  (loop [i 0 items (transient [])]
    (if (< i size)
      (recur (inc i) (conj! items nil))
      items)))

(defn object-array
  "Returns a fixed-length, mutable native Object[]. Integer input selects
  the length and fills the array with nil; collection input copies its items
  eagerly. A fresh array compares by identity."
  [source]
  (__cljn-host-object
   native-object-array-class
   [(if (integer? source) (make-object-buffer source) (transient (vec source)))]))

(defn- array-index!
  "Throws ArrayIndexOutOfBoundsException with the JVM's message unless integer
  `i` indexes native array `array`."
  [array i]
  (when-not (and (<= 0 i) (< i (count array)))
    (throw (host-throwable 'java.lang.ArrayIndexOutOfBoundsException
                           (str "Index " i " out of bounds for length " (count array))
                           nil nil))))

(defn aget
  "Returns item `i` of a native array or a Java array handle. Byte arrays yield
  signed Bytes. Invalid indices throw ArrayIndexOutOfBoundsException."
  [array i]
  (cond
    (and (bytes? array) (integer? i)) (do (array-index! array i)
                                          (unchecked-byte (bget array i)))
    (and (native-array? array) (integer? i))
    (do (array-index! array i) (nth (__cljn-host-object-slot array 0) i))
    (__cljn-jvm 5 array nil) (__cljn-jvm 2 "java.lang.reflect.Array" ["get" array i])
    :else (host-unsupported "aget" array)))

(defn- array-store!
  "Stores `v` at index `i` of native Object[] or long[] `array` and writes its
  storage back to slot 0 (#1312): a native transient changes in place, while
  the interpreter's transients are persistent, so `assoc!` there returns the
  new storage."
  [array i v]
  (__cljn-host-object-set! array 0 (assoc! (__cljn-host-object-slot array 0) i v)))

(defn- array-accepts?
  "Whether native array `array` can hold `v`: a long[] a Long or Byte, a
  char[] a char, a short[] an integer in -32768..32767 or a Byte (#1313), and
  an Object[] any value."
  [array v]
  (cond
    (native-long-array? array) (or (int? v) (__cljn-byte? v))
    (native-char-array? array) (char? v)
    (native-short-array? array) (or (__cljn-byte? v) (and (int? v) (<= -32768 v 32767)))
    :else true))

(defn aset
  "Stores and returns v at index i of a native array or Java array handle.
  Native byte arrays require Bytes, long arrays a Long or Byte, char arrays a
  char and short arrays an integer that fits a short, as on the JVM, which
  throws IllegalArgumentException for another value. Invalid indices throw
  ArrayIndexOutOfBoundsException."
  [array i v]
  (cond
    (and (bytes? array) (integer? i) (__cljn-byte? v)) (do (array-index! array i)
                                                           (__cljn-bset! array i (byte-octet v))
                                                           v)
    (and (native-array? array) (integer? i))
    (do (array-index! array i)
        (when-not (array-accepts? array v)
          (throw (host-throwable 'java.lang.IllegalArgumentException
                                 "No matching method aset found taking 3 args" nil nil)))
        (array-store! array i (if (or (native-long-array? array) (native-short-array? array))
                                 (long v)
                                 v))
        v)
    (__cljn-jvm 5 array nil) (do (__cljn-jvm 2 "cljn.bridge.Invoke" ["arraySet" array i v])
                                 v)
    :else (host-unsupported "aset" array)))

(defn alength
  "Returns the length of a byte array, native Object[] or long[], or Java
  array handle. Other values throw `:unsupported-host-call`. O(1)."
  [array]
  (cond
    (or (bytes? array) (native-array? array)) (count array)
    (__cljn-jvm 5 array nil) (__cljn-jvm 2 "java.lang.reflect.Array" ["getLength" array])
    :else (host-unsupported "alength" array)))

(defn- array-items
  "The items of native array `array` in index order, read with `aget`. Eager."
  [array]
  (mapv #(aget array %) (range (alength array))))

(defn aclone
  "Returns a shallow copy of a byte array or native Object[] (#999), long[]
  (#1092), char[] or short[] (#1313) of the same length. Eager, O(n). A Java array handle or another value throws
  `:unsupported-host-call`, where the JVM clones every array type."
  [array]
  (cond
    (bytes? array) (byte-array (array-items array))
    (native-array? array) (typed-array-of (__cljn-host-object-class array) (array-items array))
    :else (host-unsupported "aclone" array)))

(defn- array-type-text
  "The JVM's text for the type of native array `array` in `System/arraycopy`
  messages: `object array` for Object[], else its component type."
  [array]
  (cond
    (native-object-array? array) "object array"
    (native-long-array? array) "long"
    (native-char-array? array) "char"
    (native-short-array? array) "short"
    :else "byte"))

(defn- arraycopy-failure
  "Throws `exception-class` with the `arraycopy: ` message `text`, as the JVM
  does."
  [exception-class text]
  (throw (host-throwable exception-class (str "arraycopy: " text) nil nil)))

(defn- check-arraycopy
  "Throws the JVM's exception unless `length` items from index `src-pos` of
  `src` fit at `dest-pos` of `dest`, two native arrays of the same type, in
  the order HotSpot checks them."
  [src src-pos dest dest-pos length]
  (doseq [[array role] [[src "source"] [dest "destination"]]]
    (when-not (or (bytes? array) (native-array? array))
      (arraycopy-failure 'java.lang.ArrayStoreException
                         (str role " type " (.getName (class array)) " is not an array"))))
  (let [src-type (array-type-text src)
        dest-type (array-type-text dest)
        bounds (fn [what index array]
                 (arraycopy-failure 'java.lang.ArrayIndexOutOfBoundsException
                                    (str what " " index " out of bounds for "
                                         (array-type-text array) "[" (alength array) "]")))]
    (when-not (= src-type dest-type)
      (arraycopy-failure 'java.lang.ArrayStoreException
                         (str "type mismatch: can not copy " src-type "[] into " dest-type "[]")))
    (cond
      (neg? src-pos) (bounds "source index" src-pos src)
      (neg? dest-pos) (bounds "destination index" dest-pos dest)
      (neg? length) (arraycopy-failure 'java.lang.ArrayIndexOutOfBoundsException
                                       (str "length " length " is negative"))
      (> (+ src-pos length) (alength src)) (bounds "last source index" (+ src-pos length) src)
      (> (+ dest-pos length) (alength dest)) (bounds "last destination index" (+ dest-pos length) dest))))

(defn __cljn-host-System-arraycopy-5
  "`(System/arraycopy src src-pos dest dest-pos length)`: copies `length` items
  of native array `src` from `src-pos` into native array `dest` from
  `dest-pos`, as if through a temporary copy, so overlapping ranges of one
  array copy correctly (#1078). Both arrays must have the same type; returns
  nil. Throws the JVM's ArrayStoreException and ArrayIndexOutOfBoundsException.
  A Java array handle is unsupported. O(length)."
  [src src-pos dest dest-pos length]
  (check-arraycopy src src-pos dest dest-pos length)
  (let [items (mapv #(aget src %) (range src-pos (+ src-pos length)))]
    (dotimes [i length]
      (aset dest (+ dest-pos i) (nth items i))))
  nil)

(defn- padded-items
  "The first `n` items of native array `array`, followed by `fill` up to `n`."
  [array n fill]
  (vec (take n (concat (array-items array) (repeat fill)))))

(defn __cljn-host-Arrays-copyOf-2
  "`(java.util.Arrays/copyOf array n)`: a fresh native array of the type of
  `array`, a byte[], long[] or Object[], holding its first `n` items, padded
  with 0 or nil (#1130). Eager, O(n). A negative `n` throws
  NegativeArraySizeException with the JVM's message; another array or a
  non-integer `n` throws `:unsupported-host-call`."
  [array n]
  (cond
    (not (integer? n)) (host-unsupported "copyOf" n)
    (neg? n) (throw (host-throwable 'java.lang.NegativeArraySizeException (str n) nil nil))
    (bytes? array) (byte-array (padded-items array n 0))
    (native-object-array? array) (object-array (padded-items array n nil))
    (native-long-array? array) (long-array-of (padded-items array n 0))
    :else (host-unsupported "copyOf" array)))

(defn __cljn-host-Arrays-copyOfRange-3
  "`(java.util.Arrays/copyOfRange array from to)`: a fresh native array of
  the type of `array` holding its items from index `from` up to `to`, padded
  with 0 or nil past its end (#1259). Eager, O(to - from). `from` above `to`
  throws IllegalArgumentException \"from > to\"; `from` outside the array
  throws the ArrayIndexOutOfBoundsException of `System/arraycopy`, as the
  JVM's copy does. Another array or bound throws `:unsupported-host-call`."
  [array from to]
  (cond
    (not (integer? from)) (host-unsupported "copyOfRange" from)
    (not (integer? to)) (host-unsupported "copyOfRange" to)
    (> from to) (throw (host-throwable 'java.lang.IllegalArgumentException
                                       (str from " > " to) nil nil))
    :else (let [length (- to from)
                ;; copyOf of an empty copy is a blank array of the same type.
                copy (__cljn-host-Arrays-copyOf-2 (__cljn-host-Arrays-copyOf-2 array 0) length)]
            (__cljn-host-System-arraycopy-5 array from copy 0 (min (- (alength array) from) length))
            copy)))

(defn __cljn-host-System-identityHashCode-1
  "`(System/identityHashCode x)`: a nonnegative int stable for `x`, 0 for nil;
  objects hash by address, since the native GC does not move them (#1078)."
  [x]
  (__cljn-hasheq 4 x nil))

(defn- fill-java-array
  "Stores the items of `coll` in Java array handle `array` from index 0 and
  returns `array`. Eager; one bridge call per item."
  [array coll]
  (loop [i 0 s (seq coll)]
    (if s
      (do (aset array i (first s))
          (recur (inc i) (next s)))
      array)))

(defn into-array
  "Returns a new Java array holding the items of `aseq`, with `--jvm-interop`
  (#597). Its component is class `c`, such as `String`, or else the class of
  the first item (Object when it is nil), as on the JVM; an item of another
  class throws IllegalArgumentException. Items are copied as bridge arguments, so
  a keyword is its text; a native collection item is `:jvm-unsupported-value`.
  The array is a handle, usable as a varargs argument. Without the bridge it
  throws `:unsupported`. Eager, one bridge call per item."
  ([aseq]
   (fill-java-array (java-array-call "into-array" {} "cljn.bridge.Invoke" "newArrayLike"
                                     [(first aseq) (count aseq)])
                    aseq))
  ([c aseq]
   (fill-java-array (java-array-call "into-array" {:class c} "cljn.bridge.Invoke" "newArray"
                                     [(java-array-type c) (count aseq)])
                    aseq)))

(defn to-array
  "Eagerly copies coll into a fresh Object[]. Uses a Java array handle when
  the JVM bridge is enabled (#597) and a native Object[] otherwise."
  [coll]
  (if (__cljn-jvm 7 nil nil)
    (fill-java-array (java-array-call "to-array" {} "cljn.bridge.Invoke" "newArray"
                                      ["java.lang.Object" (count coll)])
                     coll)
    (object-array coll)))

(defn __cljn-host-PersistentList-create-1
  "Copies items into a persistent list in encounter order. Eager."
  [items]
  (apply list items))

(defn- duplicate-reader-key
  "Reports a duplicate value or key in a checked Clojure reader collection."
  [item]
  (throw (host-throwable 'java.lang.IllegalArgumentException
                         (str "Duplicate key: " item) nil nil)))

(defn __cljn-host-PersistentHashSet-createWithCheck-1
  "Eagerly builds a set and throws on any duplicate element."
  [items]
  (reduce (fn [result item]
            (if (contains? result item)
              (duplicate-reader-key item)
              (conj result item)))
          #{} items))

(defn __cljn-host-RT-map-1
  "Copies alternating keys and values from a native Object[] into a map.
  Duplicate keys or an unmatched final key throw IllegalArgumentException."
  [entries]
  (when-not (or (nil? entries) (native-object-array? entries))
    (host-unsupported "RT/map" entries))
  (loop [result {} items (seq entries)]
    (if items
      (let [k (first items)
            tail (next items)]
        (when-not tail
          (throw (host-throwable 'java.lang.IllegalArgumentException
                                 "RT/map requer pares de chave e valor" nil nil)))
        (when (contains? result k) (duplicate-reader-key k))
        (recur (assoc result k (first tail)) (next tail)))
      result)))

;; Constructor reflection (#933). `table` is the build's synthesized
;; `__cljn-constructor-table`: each record or deftype class value to
;; `{:name jvm-class-name :arity n :new positional-factory :record bool}`.

(defn __cljn-host-getConstructors-0
  "`(.getConstructors c)` (#933): a native Object[] of the constructors of class
  value `c` in `table`: the positional constructor of a program record or
  deftype, a java.lang.reflect.Constructor whose slots are the class and its
  arity. Unlike the JVM, a record's extension constructors (with `__meta` and
  `__extmap`) are not listed, and other classes list none."
  [c table]
  (object-array (if-let [entry (get table c)]
                  [(__cljn-host-object 'java.lang.reflect.Constructor [c (:arity entry)])]
                  [])))

(defn __cljn-host-getParameterTypes-0
  "`(.getParameterTypes ctor)` (#933): a native Object[] holding the class
  `java.lang.Object` once per parameter of Constructor `ctor`, as for a record
  or deftype field without a type hint. Other receivers throw
  `:unsupported-host-call`."
  [ctor]
  (if (= 'java.lang.reflect.Constructor (__cljn-host-object-class ctor))
    (object-array (repeat (__cljn-host-object-slot ctor 1) 'java.lang.Object))
    (host-unsupported "getParameterTypes" ctor)))

(defn __cljn-host-Reflector-invokeConstructor-2
  "`(Reflector/invokeConstructor c args)` (#933): a new instance of record or
  deftype class value `c` from the items of Object[] `args`, through its
  positional factory in `table`. Another class or arity throws
  IllegalArgumentException `No matching ctor found for class <name>`."
  [c args table]
  (let [entry (get table c)]
    (if (and entry (= (:arity entry) (count args)))
      (apply (:new entry) (seq args))
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "No matching ctor found for class " (if entry (:name entry) c))
                             nil nil)))))

(defn __cljn-host-Reflector-invokeStaticMethod-3
  "`(Reflector/invokeStaticMethod c method args)` (#933): only a record's
  `create` with one map, the record of the map's field values with its other
  entries as extension keys, as `map->R` builds it. Anything else throws
  IllegalArgumentException `No matching method <method> found taking <n> args`."
  [c method args table]
  (let [entry (get table c)]
    (if (and (:record entry) (= "create" method) (= 1 (count args)))
      (reduce-kv assoc (apply (:new entry) (repeat (:arity entry) nil)) (aget args 0))
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "No matching method " method " found taking "
                                  (count args) " args")
                             nil nil)))))

;; INVARIANT: the value of the static field clojure.lang.RT/checkSpecAsserts
;; (#1353): false, the JVM's default without the clojure.spec.check-asserts
;; system property, until a `set!` of the field changes it.
(def ^:private check-spec-asserts (volatile! false))

(defn __cljn-host-RT-checkSpecAsserts
  "`clojure.lang.RT/checkSpecAsserts`: whether clojure.spec.alpha's `assert`
  checks, false until a `set!` of the field (#1353). Unlike the JVM, the
  `clojure.spec.check-asserts` system property is not read."
  []
  @check-spec-asserts)

(defn __cljn-host-RT-checkSpecAsserts-1
  "`(set! clojure.lang.RT/checkSpecAsserts flag)`: stores `flag` in the field
  and returns it (#1353)."
  [flag]
  (vreset! check-spec-asserts flag))

(defn __cljn-host-RT-nextID-0
  "Returns the next runtime ID from the same counter as gensym."
  []
  (__cljn-gensym-next))

(defn- decode-utf-8
  "The string of byte array `bs` decoded as UTF-8, malformed input replaced by
  U+FFFD as `new String(bytes, UTF_8)` does."
  [bs]
  (if (valid-utf8? bs) (bytes->string bs) (utf8-decode-replacing (bytes->vec bs))))

(declare units->string)

(defn __cljn-host-new-String-1
  "`(String. x)`: byte array `x` decoded as UTF-8 (the JVM default charset), with
  malformed input replaced by U+FFFD, the UTF-16 units of char array `x`
  (#1313), or a string `x` itself. Other values throw `:unsupported-host-call`."
  [x]
  (cond
    (bytes? x) (decode-utf-8 x)
    (native-char-array? x) (units->string (map int (array-items x)))
    (string? x) x
    :else (host-unsupported "String." x)))

(defn __cljn-host-new-String-2
  "`(String. bytes charset)`: byte array `bytes` decoded with UTF-8 `charset`, a
  name or a Charset value, with malformed input replaced by U+FFFD. Another
  charset name throws UnsupportedEncodingException with the name as message, as
  the JVM does only for names it does not support."
  [bs charset]
  (cond
    (not (bytes? bs)) (host-unsupported "String." bs)
    (utf-8-charset? charset) (decode-utf-8 bs)
    (string? charset) (throw (host-throwable 'java.io.UnsupportedEncodingException
                                             charset nil nil))
    :else (host-unsupported "String." charset)))

(defn- check-from-size!
  "Throws `exception-class` with the JVM's message `Range [from, from + size)
  out of bounds for length length` unless `size` items from index `from` fit
  in `length` (Preconditions.checkFromIndexSize, #1313)."
  [exception-class from size length]
  (when (or (neg? from) (neg? size) (> from (- length size)))
    (throw (host-throwable exception-class
                           (str "Range [" from ", " from " + " size ") out of bounds for length "
                                length)
                           nil nil))))

(defn __cljn-host-new-String-3
  "`(String. buffer offset n)`: the string of the `n` UTF-16 units of char
  array `buffer` from index `offset` (#1313). A range outside `buffer` throws
  StringIndexOutOfBoundsException with the JVM's message; byte arrays and
  other values throw `:unsupported-host-call`. O(n)."
  [buffer offset n]
  (when-not (native-char-array? buffer)
    (host-unsupported "String." buffer))
  (check-from-size! 'java.lang.StringIndexOutOfBoundsException offset n (alength buffer))
  (units->string (map #(int (aget buffer %)) (range offset (+ offset n)))))

(defn- store-units!
  "Stores the chars `units` in char array `dst` from index `at`, a range the
  caller checked. Returns nil."
  [dst at units]
  (doseq [[k unit] (map-indexed vector units)]
    (array-store! dst (+ at k) unit)))

(defn __cljn-host-getChars-4
  "`(.getChars s begin end dst at)`: copies UTF-16 units `begin` to `end` of
  string `s` into char array `dst` from index `at` (#1313) and returns nil. A
  range outside `s` or `dst` throws StringIndexOutOfBoundsException with the
  JVM's message; other receivers throw `:unsupported-host-call`. O(end -
  begin)."
  [s begin end dst at]
  (when-not (and (string? s) (native-char-array? dst))
    (host-unsupported "getChars" s))
  (when (or (neg? begin) (> begin end) (> end (count s)))
    (throw (host-throwable 'java.lang.StringIndexOutOfBoundsException
                           (str "Range [" begin ", " end ") out of bounds for length " (count s))
                           nil nil)))
  (check-from-size! 'java.lang.StringIndexOutOfBoundsException at (- end begin) (alength dst))
  (store-units! dst at (map #(nth s %) (range begin end))))

(def ^:private base64-alphabet
  "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/")

(defn __cljn-host-Base64-getEncoder-0
  "`(Base64/getEncoder)`: the basic Base64 encoder, with padding (RFC 4648)."
  []
  (__cljn-host-object 'java.util.Base64$Encoder []))

(defn __cljn-host-Base64-getDecoder-0
  "`(Base64/getDecoder)`: the basic Base64 decoder (RFC 4648)."
  []
  (__cljn-host-object 'java.util.Base64$Decoder []))

(defn- base64-encode-unit
  "Appends to vector `out` the four ASCII codes encoding the `k` (1..3) octets of
  byte array `bs` at index `i`, padded with `=` (61)."
  [out bs i k]
  (let [octet (fn [j] (if (< j k) (bget bs (+ i j)) 0))
        bits (+ (* (octet 0) 65536) (* (octet 1) 256) (octet 2))
        code (fn [weight] (int (nth base64-alphabet (mod (quot bits weight) 64))))]
    (-> out
        (conj (code 262144))
        (conj (code 4096))
        (conj (if (> k 1) (code 64) 61))
        (conj (if (> k 2) (code 1) 61)))))

(defn __cljn-host-encode-1
  "`(.encode encoder bs)`: a new byte array with the basic Base64 encoding of byte
  array `bs`, padded with `=`. Eager, O(n). Other receivers or arguments throw
  `:unsupported-host-call`."
  [encoder bs]
  (if (and (= 'java.util.Base64$Encoder (__cljn-host-object-class encoder)) (bytes? bs))
    (let [n (count bs)]
      (loop [i 0 out []]
        (if (< i n)
          (recur (+ i 3) (base64-encode-unit out bs i (min 3 (- n i))))
          (bytes-of-vec out))))
    (host-unsupported "encode" bs)))

(defn- base64-error
  "Throws IllegalArgumentException with the JDK Base64 decoder's `message`."
  [message]
  (throw (host-throwable 'java.lang.IllegalArgumentException message nil nil)))

(defn- base64-value
  "The sextet of ASCII code `b` in the basic alphabet, -2 for `=`, or -1."
  [b]
  (cond
    (and (<= 65 b) (<= b 90)) (- b 65)
    (and (<= 97 b) (<= b 122)) (- b 71)
    (and (<= 48 b) (<= b 57)) (+ b 4)
    (= b 43) 62
    (= b 47) 63
    (= b 61) -2
    :else -1))

(defn- base64-illegal
  "Throws the error of illegal input byte `b` (0..255), named in signed
  lowercase hex as the JDK's Integer.toString(b, 16)."
  [b]
  (let [signed (if (> b 127) (- b 256) b)
        magnitude (if (neg? signed) (- signed) signed)]
    (base64-error (str "Illegal base64 character " (when (neg? signed) "-")
                       (format "%x" magnitude)))))

(defn- base64-padding-end
  "The index after the `=` padding that ends a unit at index `sp` (just past the
  first `=`) with `shift` bits pending, as the JDK decoder accepts it; a lone
  `=` after two sextets or a `=` opening a unit throws."
  [src sp shift]
  (cond
    (= shift 18) (base64-error "Input byte array has wrong 4-byte ending unit")
    (not= shift 6) sp
    (and (< sp (count src)) (= 61 (nth src sp))) (inc sp)
    :else (base64-error "Input byte array has wrong 4-byte ending unit")))

(defn- base64-flush
  "Appends to `out` the octets left in `bits` when decoding stops with `shift`;
  a unit with a single sextet throws."
  [out bits shift]
  (case shift
    6 (conj out (quot bits 65536))
    0 (-> out (conj (quot bits 65536)) (conj (mod (quot bits 256) 256)))
    12 (base64-error "Last unit does not have enough valid bits")
    out))

(defn- base64-emit
  "Appends the three octets of the 24-bit unit `bits` to `out`."
  [out bits]
  (-> out (conj (quot bits 65536)) (conj (mod (quot bits 256) 256)) (conj (mod bits 256))))

(defn- base64-decode-octets
  "Decodes vector `src` of input bytes (0..255) as the JDK basic decoder:
  returns `[octets end]`, where `end` is the index after the last consumed byte
  (padding included). Illegal bytes and malformed padding throw."
  [src]
  (let [n (count src)]
    (loop [sp 0 bits 0 shift 18 out []]
      (if (= sp n)
        [(base64-flush out bits shift) sp]
        (let [b (nth src sp)
              v (base64-value b)]
          (cond
            (= v -2) (let [end (base64-padding-end src (inc sp) shift)]
                       [(base64-flush out bits shift) end])
            (neg? v) (base64-illegal b)
            (zero? shift) (recur (inc sp) 0 18 (base64-emit out (+ bits v)))
            :else (recur (inc sp) (+ bits (* v (case shift 18 262144 12 4096 64)))
                         (- shift 6) out)))))))

(defn- base64-source
  "The input bytes (0..255) of `.decode` argument `x`: a byte array, or a
  string encoded as ISO-8859-1 (other characters become `?`); nil otherwise."
  [x]
  (cond
    (bytes? x) (bytes->vec x)
    (string? x) (mapv (fn [c] (let [u (int c)] (if (< u 256) u 63))) x)))

(defn __cljn-host-decode-1
  "`(.decode decoder x)`: a new byte array decoded from the basic Base64 byte
  array or string `x`, padding optional. Input of one byte, an illegal byte,
  malformed padding or bytes after the padding throw IllegalArgumentException
  with the JDK's message. Eager, O(n). Other receivers or arguments throw
  `:unsupported-host-call`."
  [decoder x]
  (let [src (base64-source x)
        n (count src)]
    (cond
      (not (and src (= 'java.util.Base64$Decoder (__cljn-host-object-class decoder))))
      (host-unsupported "decode" x)
      (= n 1) (base64-error "Input byte[] should at least have 2 bytes for base64 bytes")
      :else (let [[out end] (base64-decode-octets src)]
              (when (< end n)
                (base64-error (str "Input byte array has incorrect ending byte at " end)))
              (bytes-of-vec out)))))

;; -- StringTokenizer and MapEntry (ring.util.codec form decoding, #453) -------

(defn __cljn-host-new-StringTokenizer-2
  "`(StringTokenizer. s delims)`: a tokenizer over string `s` whose delimiters
  are the UTF-16 units of string `delims`; a host object with slots `[s
  delimiter-set position]`. Delimiters are never returned as tokens. Other
  arguments throw `:unsupported-host-call`."
  [s delims]
  (if (and (string? s) (string? delims))
    (__cljn-host-object 'java.util.StringTokenizer [s (into #{} delims) 0])
    (host-unsupported "StringTokenizer." s)))

(defn __cljn-host-new-StringTokenizer-1
  "`(StringTokenizer. s)` (#976): a tokenizer over string `s` with the JVM's
  default delimiters, space, tab, newline, carriage return and form feed."
  [s]
  (__cljn-host-new-StringTokenizer-2 s " \t\n\r\f"))

(defn- tokenizer-skip
  "The first index at or after `i` of string `s` whose unit is (when `in?`) or
  is not (when not `in?`) in set `delims`, or the length of `s`."
  [s delims i in?]
  (let [n (count s)]
    (loop [i i]
      (if (and (< i n) (= in? (contains? delims (nth s i))))
        (recur (inc i))
        i))))

(defn- tokenizer-start
  "The index of the next token of StringTokenizer `t` for host member `member`,
  or the length of its string when no token remains; other receivers throw
  `:unsupported-host-call`."
  [t member]
  (if (= 'java.util.StringTokenizer (__cljn-host-object-class t))
    (tokenizer-skip (__cljn-host-object-slot t 0) (__cljn-host-object-slot t 1)
                    (__cljn-host-object-slot t 2) true)
    (host-unsupported member t)))

(defn __cljn-host-hasMoreTokens-0
  "`(.hasMoreTokens t)`: whether StringTokenizer `t` has another token."
  [t]
  (< (tokenizer-start t "hasMoreTokens") (count (__cljn-host-object-slot t 0))))

(defn __cljn-host-nextToken-0
  "`(.nextToken t)`: the next token of StringTokenizer `t`, a maximal run of
  non-delimiter units, advancing past it; with no token left, throws
  NoSuchElementException without a message."
  [t]
  (let [start (tokenizer-start t "nextToken")
        s (__cljn-host-object-slot t 0)]
    (when (= start (count s))
      (throw (host-throwable 'java.util.NoSuchElementException nil nil nil)))
    (let [end (tokenizer-skip s (__cljn-host-object-slot t 1) start false)]
      (__cljn-host-object-set! t 2 end)
      (subs s start end))))

(defn __cljn-host-hasMoreElements-0
  "`(.hasMoreElements e)` of java.util.Enumeration `e` (#976): for a
  StringTokenizer, whether it has another token."
  [e]
  (__cljn-host-hasMoreTokens-0 e))

(defn __cljn-host-nextElement-0
  "`(.nextElement e)` of java.util.Enumeration `e` (#976): for a
  StringTokenizer, its next token, or NoSuchElementException past the end."
  [e]
  (__cljn-host-nextToken-0 e))

(defn enumeration-seq
  "Returns a seq of the remaining elements of java.util.Enumeration `e`, or nil
  when it has none, as on the JVM: the first element is read when the seq is
  created and each later one when the seq reaches it, so reads of `e` in
  between are not seen twice. Natively the only Enumeration is a
  StringTokenizer; other values throw `:unsupported-host-call`."
  [e]
  (when (__cljn-host-hasMoreElements-0 e)
    (cons (__cljn-host-nextElement-0 e) (lazy-seq (enumeration-seq e)))))

(defn __cljn-host-new-MapEntry-2
  "`(MapEntry. k v)`: the map entry `[k v]`, a clojure.lang.MapEntry for
  `class`, `map-entry?` and protocol dispatch, equal to the vector `[k v]`
  (#1116)."
  [k v]
  (__cljn-map-entry k v))

(defn __cljn-host-new-ByteArrayInputStream-1
  "`(ByteArrayInputStream. b)`: a native byte input stream over byte array `b`.
  Another argument throws `:unsupported-host-call`."
  [b]
  (if (bytes? b) (byte-input-stream b) (host-unsupported "ByteArrayInputStream." b)))

(defn __cljn-host-new-StringWriter-0
  "`(StringWriter.)`: a new native string writer (#970), the writer
  `with-out-str` binds; `str` and `.toString` return its text, and `.close`
  leaves it readable, as on the JVM."
  []
  (string-writer))

(defn __cljn-host-new-ByteArrayOutputStream-0
  "`(ByteArrayOutputStream.)`: a new native byte output stream."
  []
  (byte-output-stream))

(defn __cljn-host-new-ByteArrayOutputStream-1
  "`(ByteArrayOutputStream. size)`: a new native byte output stream; `size` is
  only validated. A negative size throws IllegalArgumentException, as on the
  JVM, and a non-integer `:unsupported-host-call`."
  [size]
  (cond
    (not (int? size)) (host-unsupported "ByteArrayOutputStream." size)
    (neg? size) (throw (host-throwable 'java.lang.IllegalArgumentException
                                       (str "Negative initial size: " size) nil nil))
    :else (byte-output-stream)))

(defn __cljn-host-toByteArray-0
  "`(.toByteArray out)`: the bytes written so far to byte output stream `out`."
  [out]
  (if (byte-output? out) (output-bytes out) (host-unsupported "toByteArray" out)))

(defn __cljn-host-new-PushbackInputStream-1
  "`(PushbackInputStream. in)`: a stream reading input stream `in` that can push
  one byte back."
  [in]
  (if (input-stream? in)
    (__cljn-host-object 'java.io.PushbackInputStream [in nil])
    (host-unsupported "PushbackInputStream." in)))

(defn- pushback-reader?
  "Returns true for a sized native Java character PushbackReader."
  [r]
  (= 'java.io.PushbackReader (__cljn-host-object-class r)))

(defn- open-pushback-source
  "Returns the reader underneath r, or throws IOException after close."
  [r]
  (or (__cljn-host-object-slot r 0)
      (throw (host-throwable 'java.io.IOException "Stream closed" nil nil))))

(defn- string-reader-object?
  "Whether `x` is an emulated java.io.StringReader (#991): a host object whose
  slots, like a sized PushbackReader's, hold the native string reader (nil
  once closed), two unused slots and the pending low surrogate."
  [x]
  (= 'java.io.StringReader (__cljn-host-object-class x)))

(defn- scalar-unit!
  "The first UTF-16 unit of character `c` read for wrapper `r`, keeping the low
  surrogate of a supplementary character in `r`'s pending slot 3."
  [r c]
  (let [unit (int c)]
    (if (<= unit 65535)
      unit
      (let [offset (- unit 65536)]
        (__cljn-host-object-set! r 3 (+ 56320 (mod offset 1024)))
        (+ 55296 (quot offset 1024))))))

(defn- next-native-reader-unit!
  "Reads one UTF-16 unit, -1 at EOF, for wrapper `r` from `source`: a native
  reader that decodes Unicode scalars, or an emulated StringReader, which
  reads its own source (#991)."
  [r source]
  (if-some [pending (__cljn-host-object-slot r 3)]
    (do (__cljn-host-object-set! r 3 nil) pending)
    (if (string-reader-object? source)
      (next-native-reader-unit! source (open-pushback-source source))
      (if-some [c (read-char-from source)] (scalar-unit! r c) -1))))

(defn- read-pushback-unit!
  "Pops an unread unit or reads a unit from the wrapped reader. EOF is -1."
  [r]
  (let [source (open-pushback-source r)
        unread (__cljn-host-object-slot r 1)]
    (if (seq unread)
      (let [unit (peek unread)]
        (__cljn-host-object-set! r 1 (pop unread))
        unit)
      (if (pushback-reader? source)
        (read-pushback-unit! source)
        (next-native-reader-unit! r source)))))

(defn __cljn-host-read-1
  "Fills a native byte array from an InputStream. Returns the number of bytes
  read, -1 at EOF before reading a byte, or 0 for a zero-length buffer.
  A partial read preserves every element beyond the bytes read."
  [in buffer]
  (when-not (and (input-stream? in) (bytes? buffer))
    (host-unsupported "read" in))
  (let [size (count buffer)]
    (loop [i 0]
      (if (= i size)
        i
        (let [value (read-byte! in)]
          (if (neg? value)
            (if (zero? i) -1 i)
            (do
              (__cljn-bset! buffer i value)
              (recur (inc i)))))))))

(defn __cljn-host-write-3
  "Writes length UTF-16 units of text starting at offset. Invalid bounds
  throw IndexOutOfBoundsException before writing any text."
  [writer text offset length]
  (when-not (and (string? text) (java-int? offset) (java-int? length))
    (host-unsupported "write" text))
  (let [end (+ offset length)]
    (when (or (neg? offset) (neg? length) (> end (count text)))
      (throw (host-throwable 'java.lang.IndexOutOfBoundsException
                             "write: intervalo fora da string" nil nil)))
    (__cljn-host-write-1 writer (subs text offset end))))

(defn- appended-text
  "The text java.io.Writer.append writes for `x`: a character, a CharSequence
  (string or StringBuilder), or \"null\" for nil. Other values throw
  `:unsupported-host-call`, as no JVM overload accepts them."
  [x]
  (cond
    (nil? x) "null"
    (string? x) x
    (or (char? x) (__cljn-sb? x)) (str x)
    :else (host-unsupported "append" x)))

(defn- writer-append!
  "`(.append w x)` on java.io.Writer `w` (#1080): writes `(appended-text x)` and
  returns `w`, so appends chain as on the JVM. Other receivers throw
  `:unsupported-host-call`."
  [w x]
  (when-not (writer? w)
    (host-unsupported "append" w))
  (write-to w (appended-text x))
  w)

(defn __cljn-host-append-3
  "`(.append w csq start end)` on java.io.Writer `w` (#1080): writes the UTF-16
  units `start` (inclusive) to `end` (exclusive) of CharSequence `csq`, nil
  standing for \"null\", and returns `w`. Bounds outside `0 <= start <= end <=
  length` throw StringIndexOutOfBoundsException before writing, as
  String.subSequence does. Other receivers or arguments throw
  `:unsupported-host-call`."
  [w csq start end]
  (let [text (appended-text csq)
        length (count text)]
    (when-not (and (java-int? start) (java-int? end))
      (host-unsupported "append" start))
    (when (or (neg? start) (> start end) (> end length))
      (throw (host-throwable 'java.lang.StringIndexOutOfBoundsException
                             (str "begin " start ", end " end ", length " length)
                             nil nil)))
    (writer-append! w (subs text start end))))

(defn- unread-pushback-unit!
  "Pushes the low 16 bits of unit, or throws IOException if the buffer is full."
  [r unit]
  (open-pushback-source r)
  (let [unread (__cljn-host-object-slot r 1)]
    (when (>= (count unread) (__cljn-host-object-slot r 2))
      (throw (host-throwable 'java.io.IOException "Pushback buffer overflow" nil nil)))
    (__cljn-host-object-set! r 1 (conj unread (mod unit 65536)))
    nil))

(defn- close-pushback-reader!
  "Closes the underlying reader once and clears its buffered state."
  [r]
  (when-let [source (__cljn-host-object-slot r 0)]
    (try
      (if (or (pushback-reader? source) (string-reader-object? source))
        (close-pushback-reader! source)
        (close source))
      (finally
        (__cljn-host-object-set! r 0 nil)
        (__cljn-host-object-set! r 1 nil)
        (__cljn-host-object-set! r 3 nil))))
  nil)

;; clojure.lang.LineNumberingPushbackReader (#906): a PushbackReader of
;; capacity 1 over a java.io.LineNumberReader, as on the JVM. Slots 0, 1 and 3
;; are those of a sized PushbackReader (source, unread units, pending surrogate
;; half); slot 2 holds the line state map: the LineNumberReader's `:line` count,
;; `:skip-lf` flag and `:prev` unit kind (:none :char :eol or :eof), and the
;; reader's `:column`, `:at-line-start` flag and its value before the last read,
;; `:was-at-line-start`.

(defn- line-numbering-reader?
  "Whether `x` is a native clojure.lang.LineNumberingPushbackReader."
  [x]
  (= 'clojure.lang.LineNumberingPushbackReader (__cljn-host-object-class x)))

(defn- line-state
  "The line state map of LineNumberingPushbackReader `r`."
  [r]
  (__cljn-host-object-slot r 2))

(defn- update-line-state!
  "Merges map `changes` into the line state of `r`."
  [r changes]
  (__cljn-host-object-set! r 2 (merge (line-state r) changes)))

(defn- raw-line-unit!
  "The next UTF-16 unit of LineNumberingPushbackReader `r`'s source, skipping a
  LF that follows a CR, as java.io.LineNumberReader does; -1 at EOF."
  [r]
  (let [unit (next-native-reader-unit! r (open-pushback-source r))]
    (if (:skip-lf (line-state r))
      (do (update-line-state! r {:skip-lf false})
          (if (= unit 10) (next-native-reader-unit! r (open-pushback-source r)) unit))
      unit)))

(defn- count-line!
  "Ends a line of LineNumberingPushbackReader `r`: increments its line count and
  records `kind` (:eol or :eof) as the previous unit."
  [r kind]
  (update-line-state! r {:line (inc (:line (line-state r))) :prev kind}))

(defn- line-reader-read-eof!
  "Records EOF in LineNumberReader `r`, ending a line after other text."
  [r]
  (if (= :char (:prev (line-state r)))
    (count-line! r :eof)
    (update-line-state! r {:prev :eof})))

(defn- line-reader-read!
  "java.io.LineNumberReader.read over `r`'s source (JDK 21): CR, LF and CRLF read
  as one LF and end a line, as does EOF after other text."
  [r]
  (let [unit (raw-line-unit! r)]
    (case unit
      13 (do (update-line-state! r {:skip-lf true}) (count-line! r :eol) 10)
      10 (do (count-line! r :eol) 10)
      -1 (do (line-reader-read-eof! r) -1)
      (do (update-line-state! r {:prev :char}) unit))))

(defn- units->string
  "The string of UTF-16 `units`, joining surrogate pairs."
  [units]
  (loop [out [] s (seq units)]
    (if-not s
      (apply str out)
      (let [u (first s) low (second s)]
        (if (and (<= 55296 u 56319) low (<= 56320 low 57343))
          (recur (conj out (char (+ 65536 (* 1024 (- u 55296)) (- low 56320)))) (next (next s)))
          (recur (conj out (char u)) (next s)))))))

(defn- line-reader-line!
  "java.io.LineNumberReader.readLine over `r`'s source: the text up to a CR, LF,
  CRLF or EOF, which ends a line, or nil at EOF, which ends one only after
  other text (JDK 21)."
  [r]
  (loop [units []]
    (let [unit (raw-line-unit! r)]
      (cond
        (and (= -1 unit) (empty? units)) (do (line-reader-read-eof! r) nil)
        (= -1 unit) (do (count-line! r :eof) (units->string units))
        (= 13 unit) (do (update-line-state! r {:skip-lf true}) (count-line! r :eol)
                        (units->string units))
        (= 10 unit) (do (count-line! r :eol) (units->string units))
        :else (recur (conj units unit))))))

(defn- line-numbering-read!
  "LineNumberingPushbackReader.read: the next unread or source unit, updating
  the column and the at-line-start flag; -1 at EOF."
  [r]
  (let [unread (__cljn-host-object-slot r 1)
        unit (if (seq unread)
               (do (open-pushback-source r)
                   (__cljn-host-object-set! r 1 (pop unread))
                   (peek unread))
               (line-reader-read! r))
        line-end? (or (= unit 10) (= unit -1))
        state (line-state r)]
    (update-line-state! r {:was-at-line-start (:at-line-start state)
                           :at-line-start line-end?
                           :column (if line-end? 1 (inc (:column state)))})
    unit))

(defn- line-numbering-unread!
  "LineNumberingPushbackReader.unread: pushes `unit` back, restoring the
  at-line-start flag and decrementing the column; a second pushed unit throws
  IOException `Pushback buffer overflow`."
  [r unit]
  (open-pushback-source r)
  (when (seq (__cljn-host-object-slot r 1))
    (throw (host-throwable 'java.io.IOException "Pushback buffer overflow" nil nil)))
  (__cljn-host-object-set! r 1 [(mod unit 65536)])
  (let [state (line-state r)]
    (update-line-state! r {:at-line-start (:was-at-line-start state)
                           :column (dec (:column state))}))
  nil)

(defn __cljn-host-read-0
  "Reads the next byte of an InputStream or UTF-16 unit of a sized
  PushbackReader, LineNumberingPushbackReader (#906) or StringReader (#991).
  EOF returns -1; a closed reader throws IOException `Stream closed`."
  [in]
  (cond
    (input-stream? in) (read-byte! in)
    (pushback-reader? in) (read-pushback-unit! in)
    (string-reader-object? in) (next-native-reader-unit! in (open-pushback-source in))
    (line-numbering-reader? in) (line-numbering-read! in)
    :else (host-unsupported "read" in)))

(defn- pushback-char-array!
  "Throws `:unsupported-host-call` for `member` unless `r` is a sized
  PushbackReader and `buffer` a char array (#1313)."
  [member r buffer]
  (when-not (and (pushback-reader? r) (native-char-array? buffer))
    (host-unsupported member r)))

(defn __cljn-host-read-3
  "`(.read r buffer offset n)`: reads up to `n` UTF-16 units of PushbackReader
  `r`, its unread units first, into char array `buffer` from `offset` (#1313).
  Returns the number read, 0 for `n` 0, or -1 at EOF before a unit. Unlike
  the JVM, which returns what its source has ready, it reads until `n` units
  or EOF. A range outside `buffer` throws IndexOutOfBoundsException; another
  receiver or buffer, such as an InputStream, throws
  `:unsupported-host-call`."
  [r buffer offset n]
  (pushback-char-array! "read" r buffer)
  (check-from-size! 'java.lang.IndexOutOfBoundsException offset n (alength buffer))
  (loop [k 0]
    (if (= k n)
      k
      (let [unit (read-pushback-unit! r)]
        (if (neg? unit)
          (if (zero? k) -1 k)
          (do (array-store! buffer (+ offset k) (char unit))
              (recur (inc k))))))))

(defn __cljn-host-unread-3
  "`(.unread r buffer offset n)`: pushes the `n` units of char array `buffer`
  from `offset` back into PushbackReader `r`, so the next read returns
  `buffer[offset]` first (#1313). Returns nil. More units than the free
  pushback space throw IOException `Pushback buffer overflow`, pushing none."
  [r buffer offset n]
  (pushback-char-array! "unread" r buffer)
  (open-pushback-source r)
  (let [unread (__cljn-host-object-slot r 1)]
    (when (> (+ (count unread) n) (__cljn-host-object-slot r 2))
      (throw (host-throwable 'java.io.IOException "Pushback buffer overflow" nil nil)))
    (__cljn-host-object-set! r 1 (into unread
                                       (map #(int (aget buffer %))
                                            (range (+ offset n -1) (dec offset) -1))))
    nil))

(defn __cljn-host-unread-1
  "Pushes a byte back into a PushbackInputStream, or a UTF-16 unit into
  a sized PushbackReader or a LineNumberingPushbackReader (#906). A full
  buffer throws IOException."
  [in unit]
  (cond
    (and (pushback-reader? in) (java-int? unit)) (unread-pushback-unit! in unit)
    (and (line-numbering-reader? in) (java-int? unit)) (line-numbering-unread! in unit)
    (not (and (pushback-input? in) (int? unit))) (host-unsupported "unread" in)
    (seq (__cljn-host-object-slot in 1))
    (throw (host-throwable 'java.io.IOException "Push back buffer is full" nil nil))
    :else (__cljn-host-object-set! in 1 (list (mod unit 256)))))

(defprotocol __CljnDeftypeCloseable
  (__cljn-deftype-close [x] "Runs the inline close implementation associated with x's deftype."))

(defn __cljn-with-open-close
  "Closes a with-open resource through its deftype implementation or the
  existing Native handle primitive. Discards a deftype method's result."
  [x]
  (cond
    (satisfies? __CljnDeftypeCloseable x) (do (__cljn-deftype-close x) nil)
    (or (pushback-reader? x) (line-numbering-reader? x) (string-reader-object? x))
    (close-pushback-reader! x)
    :else (close x)))

(defn __cljn-host-close-0
  "`(.close x)`: closes a native stream or writer, or the stream under a
  PushbackInputStream or a channel (#422); also runs inline deftype Closeable
  methods. Returns nil. Other receivers throw
  `:unsupported-host-call`."
  [x]
  (cond
    (or (pushback-reader? x) (line-numbering-reader? x) (string-reader-object? x))
    (close-pushback-reader! x)
    (pushback-input? x) (__cljn-host-close-0 (__cljn-host-object-slot x 0))
    (piped-input? x) (do (__cljn-host-object-set! x 1 :closed) nil)
    (or (writable-channel? x) (readable-channel? x))
    (__cljn-host-close-0 (__cljn-host-object-slot x 0))
    (closeable? x) (close x)
    (satisfies? __CljnDeftypeCloseable x) (do (__cljn-deftype-close x) nil)
    :else (host-unsupported "close" x)))

(defn __cljn-host-flush-0
  "`(.flush w)`: flushes writer or output stream `w`; returns nil."
  [w]
  (if (writer? w) (flush-writer w) (host-unsupported "flush" w)))

(defn __cljn-host-new-PrintWriter-1
  "`(PrintWriter. w)`: native writer `w` itself (#1315), which already has the
  print members, so `class` reads the writer's class, not PrintWriter. Another
  argument, such as an OutputStream, throws `:unsupported-host-call`."
  [w]
  (if (writer? w) w (host-unsupported "PrintWriter." w)))

(defn- print-writer-text
  "The text PrintWriter.print writes for `x`: `null` for nil, else `(str x)`."
  [x]
  (if (nil? x) "null" (str x)))

(defn __cljn-host-print-1
  "`(.print w x)`: writes the text of `x` to writer `w`, `null` for nil, as
  java.io.PrintWriter does (#1315); returns nil. Another receiver throws
  `:unsupported-host-call`."
  [w x]
  (when-not (writer? w) (host-unsupported "print" w))
  (write-to w (print-writer-text x))
  nil)

(defn __cljn-host-println-0
  "`(.println w)`: writes a newline to writer `w` (#1315); returns nil."
  [w]
  (when-not (writer? w) (host-unsupported "println" w))
  (write-to w "\n")
  nil)

(defn __cljn-host-println-1
  "`(.println w x)`: writes the text of `x`, as `.print` does, and a newline
  to writer `w` (#1315); returns nil."
  [w x]
  (__cljn-host-print-1 w x)
  (__cljn-host-println-0 w))

(declare __cljn-reader-class!)

(defn __cljn-host-new-InputStreamReader-2
  "`(InputStreamReader. in charset)`: a reader over the rest of input stream `in`
  decoded as UTF-8, malformed input replaced by U+FFFD as on the JVM. The bytes
  are read eagerly into a native string reader of class InputStreamReader
  (#1085). Charsets other than UTF-8
  throw `:unsupported-host-call`."
  [in charset]
  (url-utf-8! "InputStreamReader." charset)
  (if (input-stream? in)
    (__cljn-reader-class! (string-reader (utf8-decode-replacing (remaining-bytes! in)))
                          'java.io.InputStreamReader)
    (host-unsupported "InputStreamReader." in)))

(defn __cljn-host-new-InputStreamReader-1
  "`(InputStreamReader. in)`: see `__cljn-host-new-InputStreamReader-2`; the
  default charset is UTF-8, as on JDK 18 and later."
  [in]
  (__cljn-host-new-InputStreamReader-2 in "UTF-8"))

(defn __cljn-host-new-StringReader-1
  "`(StringReader. s)` (#991): an emulated reader of string `s`. `.read` returns
  its UTF-16 units, a supplementary character as a surrogate pair, then -1;
  `.ready` is true until `.close`, after which both throw IOException
  `Stream closed`. A nil `s` throws NullPointerException, another value
  `:unsupported-host-call`."
  [s]
  (cond
    (string? s) (__cljn-host-object 'java.io.StringReader [(string-reader s) nil nil nil])
    (nil? s) (throw (host-throwable 'java.lang.NullPointerException nil nil nil))
    :else (host-unsupported "StringReader." s)))

(defn __cljn-host-ready-0
  "`(.ready r)` of StringReader `r` (#991): true while it is open; a closed
  reader throws IOException `Stream closed`."
  [r]
  (if (string-reader-object? r)
    (do (open-pushback-source r) true)
    (host-unsupported "ready" r)))

(defn __cljn-host-new-PushbackReader-1
  "`(PushbackReader. r)`: native reader `r` itself, which already supports
  pushing one character back, or a one-unit sized PushbackReader over a
  StringReader (#991)."
  [r]
  (cond
    (reader? r) r
    (string-reader-object? r) (__cljn-host-object 'java.io.PushbackReader [r [] 1 nil])
    :else (host-unsupported "PushbackReader." r)))

(defn __cljn-host-new-PushbackReader-2
  "Wraps a native reader with a positive-capacity UTF-16 pushback buffer.
  Slots hold the source, unread units, capacity and any half of a pending
  surrogate pair. Closing the wrapper closes the source."
  [r size]
  (when-not (and (java-int? size) (pos? size))
    (throw (host-throwable 'java.lang.IllegalArgumentException "size <= 0" nil nil)))
  (if (or (reader? r) (pushback-reader? r) (string-reader-object? r))
    (__cljn-host-object 'java.io.PushbackReader [r [] size nil])
    (host-unsupported "PushbackReader." r)))

(defn __cljn-host-new-LineNumberingPushbackReader-1
  "`(LineNumberingPushbackReader. r)` (#906): a reader of native reader or
  StringReader (#991) `r` that counts lines and columns from 1 and pushes one
  UTF-16 unit back. CR, LF and CRLF read as one LF. Unlike the JVM, `*in*` is not one: it stays the
  native standard input."
  [r]
  (if (or (reader? r) (string-reader-object? r))
    (__cljn-host-object 'clojure.lang.LineNumberingPushbackReader
                        [r [] {:line 0 :column 1 :at-line-start true
                               :was-at-line-start false :skip-lf false :prev :none}
                         nil])
    (host-unsupported "LineNumberingPushbackReader." r)))

(defn __cljn-host-getLineNumber-0
  "`(.getLineNumber x)`: the 1-based line of LineNumberingPushbackReader `x`
  (#906), which unreading a LF does not decrement, as on the JVM, or the line
  number of StackTraceElement `x`."
  [x]
  (if (line-numbering-reader? x)
    (inc (:line (line-state x)))
    (frame-slot x 3 "getLineNumber")))

(defn __cljn-host-getColumnNumber-0
  "`(.getColumnNumber r)`: the 1-based column of LineNumberingPushbackReader `r`
  (#906), 1 after a line end; each unread decrements it."
  [r]
  (if (line-numbering-reader? r)
    (:column (line-state r))
    (host-unsupported "getColumnNumber" r)))

(defn __cljn-host-readLine-0
  "`(.readLine r)`: the rest of the current line of LineNumberingPushbackReader
  `r` without its terminator, or nil at EOF (#906). Only the first unit comes
  from the pushback buffer, as on the JVM."
  [r]
  (when-not (line-numbering-reader? r)
    (host-unsupported "readLine" r))
  (let [unit (line-numbering-read! r)]
    (case unit
      -1 nil
      10 ""
      (let [rest-of-line (line-reader-line! r)]
        (update-line-state! r {:was-at-line-start false :at-line-start true :column 1})
        (str (units->string [unit]) rest-of-line)))))

(defn __cljn-host-new-OutputStreamWriter-2
  "`(OutputStreamWriter. out charset)`: byte output stream `out` itself, whose
  text writes (`*out*` bindings, `.write`) append UTF-8, so the writer has no
  buffer of its own. Charsets other than UTF-8 throw `:unsupported-host-call`."
  [out charset]
  (url-utf-8! "OutputStreamWriter." charset)
  (if (byte-output? out) out (host-unsupported "OutputStreamWriter." out)))

(defn __cljn-host-new-OutputStreamWriter-1
  "`(OutputStreamWriter. out)`: see `__cljn-host-new-OutputStreamWriter-2`, in
  UTF-8."
  [out]
  (__cljn-host-new-OutputStreamWriter-2 out "UTF-8"))

;; java.nio buffers and channels (#422); the registry is
;; clojure-analyzer/src/host_classes/java_nio.rs. A ByteBuffer is a
;; java.nio.HeapByteBuffer host object with slots [bytes position limit]; a
;; channel is a host object whose slot 0 is its native stream.

(defn- byte-buffer?
  "Whether `x` is a java.nio.ByteBuffer host object."
  [x]
  (= 'java.nio.HeapByteBuffer (__cljn-host-object-class x)))

(defn- writable-channel?
  "Whether `x` is a channel from `Channels/newChannel` over an output stream."
  [x]
  (= 'java.nio.channels.Channels$WritableByteChannelImpl (__cljn-host-object-class x)))

(defn- readable-channel?
  "Whether `x` is a channel from `Channels/newChannel` over an input stream."
  [x]
  (= 'java.nio.channels.Channels$ReadableByteChannelImpl (__cljn-host-object-class x)))

(defn- byte-buffer-of
  "A ByteBuffer over byte array `b`, positioned at 0 with its whole size as limit."
  [b]
  (__cljn-host-object 'java.nio.HeapByteBuffer [b 0 (count b)]))

(defn- buffer-member
  "Slot `i` of ByteBuffer `bb` for member `member`; other receivers throw
  `:unsupported-host-call`."
  [bb i member]
  (if (byte-buffer? bb) (__cljn-host-object-slot bb i) (host-unsupported member bb)))

(defn __cljn-host-ByteBuffer-wrap-1
  "`(ByteBuffer/wrap b)`: a buffer over byte array `b` (shared, as on the JVM,
  though native byte arrays are immutable)."
  [b]
  (if (bytes? b) (byte-buffer-of b) (host-unsupported "wrap" b)))

(defn __cljn-host-ByteBuffer-allocate-1
  "`(ByteBuffer/allocate n)`: a buffer of `n` zero bytes. A negative `n` throws
  IllegalArgumentException with the JVM message."
  [n]
  (cond
    (not (int? n)) (host-unsupported "allocate" n)
    (neg? n) (throw (host-throwable 'java.lang.IllegalArgumentException
                                    (str "capacity < 0: (" n " < 0)") nil nil))
    :else (byte-buffer-of (bytes-of-vec (vec (repeat n 0))))))

(defn __cljn-host-position-0
  "`(.position bb)`: the index of the next byte ByteBuffer `bb` gives."
  [bb]
  (buffer-member bb 1 "position"))

(defn __cljn-host-limit-0
  "`(.limit bb)`: the index after the last byte ByteBuffer `bb` gives."
  [bb]
  (buffer-member bb 2 "limit"))

(defn __cljn-host-remaining-0
  "`(.remaining bb)`: the bytes left between position and limit of `bb`."
  [bb]
  (- (buffer-member bb 2 "remaining") (buffer-member bb 1 "remaining")))

(defn __cljn-host-hasRemaining-0
  "`(.hasRemaining bb)`: whether ByteBuffer `bb` has bytes left."
  [bb]
  (pos? (__cljn-host-remaining-0 bb)))

(defn- channel-write!
  "`(.write channel bb)` on a WritableByteChannel: writes the remaining bytes of
  ByteBuffer `bb` to the channel's stream, moves `bb`'s position to its limit
  and returns the number of bytes written."
  [channel bb]
  (let [start (buffer-member bb 1 "write")
        end (__cljn-host-object-slot bb 2)
        written (subvec (bytes->vec (__cljn-host-object-slot bb 0)) start end)]
    (write-bytes! (__cljn-host-object-slot channel 0) (bytes-of-vec written))
    (__cljn-host-object-set! bb 1 end)
    (count written)))

(defn __cljn-closeable-instance?
  "Internal: `(instance? java.io.Closeable x)` (#431): true for native streams,
  readers and writers, PushbackInputStream and PipedInputStream objects and
  channels, and deftype instances with an inline Closeable method."
  [x]
  (or (closeable? x) (pushback-reader? x) (pushback-input? x) (piped-input? x)
      (writable-channel? x) (readable-channel? x)
      (satisfies? __CljnDeftypeCloseable x)))

(defn __cljn-host-Channels-newChannel-1
  "`(Channels/newChannel stream)`: a writable channel over native byte output
  stream `stream`, or a readable channel over input stream `stream`."
  [stream]
  (cond
    (byte-output? stream)
    (__cljn-host-object 'java.nio.channels.Channels$WritableByteChannelImpl [stream])
    (input-stream? stream)
    (__cljn-host-object 'java.nio.channels.Channels$ReadableByteChannelImpl [stream])
    :else (host-unsupported "newChannel" stream)))

(defn __cljn-host-Channels-newInputStream-1
  "`(Channels/newInputStream channel)`: the input stream under a readable
  channel from `Channels/newChannel`, read from its current position; the JVM
  returns a new stream over the channel."
  [channel]
  (if (readable-channel? channel)
    (__cljn-host-object-slot channel 0)
    (host-unsupported "newInputStream" channel)))

(defn boolean
  "Returns true when `x` is truthy and false for nil and false."
  [x]
  (if x true false))

(defn boolean?
  "Returns true when `x` is the boolean `true` or `false`."
  [x]
  (or (= x true) (= x false)))

(defn simple-keyword?
  "Returns true when `x` is a keyword without a namespace."
  [x]
  (and (keyword? x) (nil? (namespace x))))

(defn ident?
  "Returns true when `x` is a keyword or a symbol."
  [x]
  (or (keyword? x) (symbol? x)))

(defn simple-ident?
  "Returns true when `x` is a keyword or symbol without a namespace."
  [x]
  (and (ident? x) (nil? (namespace x))))

(defn qualified-ident?
  "Returns true when `x` is a keyword or symbol with a namespace."
  [x]
  (and (ident? x) (some? (namespace x))))

(defn simple-symbol?
  "Returns true when `x` is a symbol without a namespace."
  [x]
  (and (symbol? x) (nil? (namespace x))))

(defn qualified-symbol?
  "Returns true when `x` is a symbol with a namespace."
  [x]
  (and (symbol? x) (some? (namespace x))))

(defn qualified-keyword?
  "Returns true when `x` is a keyword with a namespace."
  [x]
  (and (keyword? x) (some? (namespace x))))

(defn __cljn-assoc-pairs
  "Internal: returns map `m` with the alternating keys and values `kvs`
  associated in order, later keys winning; eager. A key without a value
  throws the JVM's IllegalArgumentException `No value supplied for key: k`
  (#1102). The first-class `hash-map` starts from an empty hash map (#1112)."
  [m kvs]
  (loop [m m pairs kvs]
    (cond
      (empty? pairs) m
      (empty? (rest pairs))
      (let [k (first pairs)]
        (throw (host-throwable 'java.lang.IllegalArgumentException
                               (str "No value supplied for key: " (if (nil? k) "null" k))
                               nil nil)))
      :else (recur (assoc m (first pairs) (second pairs)) (rest (rest pairs))))))

(defn array-map
  "Returns a map of the alternating keys and values `kvs`, later keys winning.
  A key without a value throws the JVM's IllegalArgumentException
  `No value supplied for key: k` (#1102); `hash-map` with an odd number of
  arguments calls this function.

  Up to 8 pairs give an array map in insertion order, as on the JVM; more give
  a hash map, where the JVM keeps an array map of any size."
  [& kvs]
  (__cljn-assoc-pairs {} kvs))

(defn sorted-map-by
  "Returns a sorted map of the alternating keys and values `keyvals`, ordered by
  comparator `cmp`, a function of two arguments read as clojure.lang.AFunction
  does: a true result means the first argument sorts first and a number gives
  the order by its sign, so `compare`, `>` and `<` all work (#1103). Keys that
  the comparator finds equal are the same key, later values winning. A key
  without a value throws the JVM's IllegalArgumentException
  `No value supplied for key: k`. A nil comparator gives the natural order of
  `sorted-map`, where the JVM throws. Eager; O(n log n) comparisons."
  [cmp & keyvals]
  (loop [m (__cljn-sorted-empty-by 0 cmp)
         pairs keyvals]
    (cond
      (empty? pairs) m
      (empty? (rest pairs))
      (let [k (first pairs)]
        (throw (host-throwable 'java.lang.IllegalArgumentException
                               (str "No value supplied for key: " (if (nil? k) "null" k))
                               nil nil)))
      :else (recur (assoc m (first pairs) (second pairs)) (rest (rest pairs))))))

(defn sorted-set-by
  "Returns a sorted set of `ks` ordered by comparator `cmp`, read as in
  `sorted-map-by` (#1103); keys that the comparator finds equal keep the first.
  A nil comparator gives the natural order of `sorted-set`, where the JVM
  throws. Eager; O(n log n) comparisons."
  [cmp & ks]
  (reduce conj (__cljn-sorted-empty-by 1 cmp) ks))

(defn tap>
  "Sends a value to the tap set and returns true. Natively there is no tap set, so
  the value is dropped; the JVM returns false only when its queue is full."
  [_x]
  true)

(defn not=
  "Returns true when the arguments are not all equal: the negation of `=`.

  Accepts one or more arguments of any type; `(not= x)` is false, as on the JVM.
  Comparison is eager and stops at the first unequal adjacent pair."
  ([_] false)
  ([x y] (not (= x y)))
  ([x y & more]
   (loop [a x b y others more]
     (cond
       (not (= a b)) true
       (empty? others) false
       :else (recur b (first others) (rest others))))))

(defn comp
  "Returns the composition of `fs`, applied right to left.

  With no function it returns `identity` and with one it returns that function.
  The rightmost function receives every argument of a call, as on the JVM; zero
  to three arguments avoid `apply`."
  ([] identity)
  ([f] f)
  ([f g]
   (fn
     ([] (f (g)))
     ([x] (f (g x)))
     ([x y] (f (g x y)))
     ([x y z] (f (g x y z)))
     ([x y z & args] (f (apply g x y z args)))))
  ([f g & fs] (reduce comp (comp f g) fs)))

(defn identity
  "Returns `x` unchanged."
  [x] x)

(defn second
  "Returns the second item of `coll`, or nil when it is absent."
  [coll] (first (rest coll)))

(defn last
  "Eagerly traverses `coll` and returns its final item, or nil when empty."
  [coll]
  (if (empty? (rest coll))
    (first coll)
    (recur (rest coll))))

(defn- lazy-join
  "Returns a lazy seq of the items of `cur` followed by the items of each
  collection in seq `more`. Empty collections are skipped iteratively, and the
  nesting depth stays constant however many collections are joined."
  [cur more]
  (lazy-seq
    (loop [s (seq cur) more more]
      (if s
        (cons (first s) (lazy-join (rest s) more))
        (when-let [m (seq more)]
          (recur (seq (first m)) (rest m)))))))

(defn concat
  "Returns a lazy seq of the items of every collection in order.

  Accepts any number of collections, nil or empty ones contributing nothing.
  Each collection is read only when the items before it are exhausted, so
  infinite collections work. With two collections, as on the JVM, the result
  continues as the second one itself once the first is exhausted, so a chain
  of `(concat xs (concat ys ...))` built step by step, as `for` does, never
  deepens."
  ([] (lazy-join nil nil))
  ([a] (lazy-join a nil))
  ([a b]
   (lazy-seq
     (if-let [s (seq a)]
       (cons (first s) (concat (rest s) b))
       b)))
  ([a b & more] (lazy-join a (cons b more))))

(defn- drain!
  "Returns the items buffered in volatile vector `buf` and empties it."
  [buf]
  (let [items (deref buf)]
    (vreset! buf [])
    items))

(defn- xform-finish
  "Completes reducing function `rf` once and returns the seq of the items it
  buffered into `buf`, the last ones a transduced seq yields."
  [rf buf]
  (rf nil)
  (seq (drain! buf)))

(defn- xform-seq
  "Returns the lazy seq of the items a transducer stack buffers into `buf`
  while `feed` passes it the inputs of `coll` one at a time. An input is read
  only when no buffered item is left; `rf` completes once, when `coll` ends or
  a step returns `reduced`."
  [rf feed buf coll]
  (lazy-seq
    (loop [coll coll]
      (cond
        (seq (deref buf)) (concat (drain! buf) (xform-seq rf feed buf coll))
        (empty? coll) (xform-finish rf buf)
        (reduced? (feed (first coll))) (xform-finish rf buf)
        :else (recur (rest coll))))))

(defn- buffering-rf
  "Returns transducer `xform` applied to a reducing function that appends
  each item to volatile vector `buf` and ignores the accumulator."
  [xform buf]
  (xform (fn ([acc] acc) ([acc x] (vreset! buf (conj (deref buf) x)) acc))))

(defn sequence
  "Returns a seq of `coll`, `()` when it is empty, or with a transducer the
  lazy seq of the items `xform` produces from the items of `coll`.

  `(sequence coll)` returns `coll` itself when it is already a seq. With
  `xform`, the inputs are read one at a time as the result is consumed, so an
  infinite `coll` works under `take`; the completion arity runs once, when
  the input ends or a step returns `reduced`. With several collections, `xform`
  receives one item of each per step and stops at the shortest. Unlike the
  JVM, inputs are not read in chunks of 32."
  ([coll] (if (seq? coll) coll (or (seq coll) (list))))
  ([xform coll]
   (let [buf (volatile! [])
         rf (buffering-rf xform buf)]
     (or (seq (xform-seq rf (fn [x] (rf nil x)) buf coll)) (list))))
  ([xform coll & colls]
   (let [buf (volatile! [])
         rf (buffering-rf xform buf)]
     (or (seq (xform-seq rf (fn [xs] (apply rf nil xs)) buf (apply map list coll colls)))
         (list)))))

(defn- eduction-reduce
  "Folds eduction `e` with `f` from `acc`: its transducer applied afresh to
  `(completing f)` over its source, as the JVM's `Eduction.reduce` does."
  [f acc e]
  (transduce (__cljn-host-object-slot e 0) (completing f) acc (__cljn-host-object-slot e 1)))

(defn eduction
  "Returns a `clojure.core.Eduction` of the transducers `xforms`, composed
  left to right, over the last argument `coll`: a reducible, seqable view that
  applies them afresh at every use.

  `reduce` with an initial value, `transduce` and `into` run the transducers
  over `coll` each time, completing them once per use. `seq`, `first`, `rest`
  and printing build a new `sequence` each time, so side effects of the
  transducers repeat as on the JVM. `count` throws
  UnsupportedOperationException, as on the JVM; `reduce` without an initial
  value throws `:unsupported-host-call`, where the JVM throws
  ClassCastException. It is sequential but not a seq or a persistent collection.
  Equality is identity, as on the JVM. Unlike the JVM, the `sequence` it
  builds reads inputs one at a time, without chunks."
  [& xforms]
  (let [xform (apply comp (butlast xforms))
        coll (last xforms)]
    (__cljn-host-object 'clojure.core.Eduction
                        [xform coll (fn [] (sequence xform coll))])))

(defn- preserving-reduced
  "Returns the step of `rf` with a `reduced` result wrapped once more, so the
  `reduce` over one inner collection of `cat` stops and hands the outer fold
  a value that is still reduced, as the JVM's private helper does."
  [rf]
  (fn [result input]
    (let [ret (rf result input)]
      (if (reduced? ret) (reduced ret) ret))))

(defn cat
  "Transducer that concatenates its inputs: each input collection is reduced
  into `rf` item by item. A step returning `reduced` inside an inner collection
  stops the whole reduction with that value, unwrapped once, as on the JVM."
  [rf]
  (let [rrf (preserving-reduced rf)]
    (fn
      ([] (rf))
      ([result] (rf result))
      ([result input] (reduce rrf result input)))))

(defn mapcat
  "Returns a lazy seq concatenating the collections returned by applying `f` to
  corresponding items from one or more collections; `(mapcat f)` returns the
  transducer `(comp (map f) cat)`.

  Stops at the shortest input, with an empty seq when any input is empty. `f` is
  called only when the items before its result are exhausted, where the JVM
  `apply concat` realizes the first few results eagerly."
  ([f] (comp (map f) cat))
  ([f coll]
   (lazy-join nil (map f coll)))
  ([f c1 c2 & colls]
   (lazy-join nil (apply map f c1 c2 colls))))

(defn count-if
  "Eagerly counts items in `coll` for which `pred` is truthy."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (inc acc) acc)) 0 coll))

(defn ex-info
  "Creates a `clojure.lang.ExceptionInfo` with message `msg`, data map `data` and
  optional `cause` (#325). A nil `data` throws IllegalArgumentException, as on
  the JVM. The value is a native host object: `type` returns its class, `catch`
  of ExceptionInfo, RuntimeException, Exception or Throwable selects it, and
  `str` gives `clojure.lang.ExceptionInfo: msg {data}`."
  ([msg data] (ex-info msg data nil))
  ([msg data cause]
   (if (nil? data)
     (throw (host-throwable 'java.lang.IllegalArgumentException
                            "Additional data must be non-nil." nil nil))
     (host-throwable 'clojure.lang.ExceptionInfo msg cause data))))

(defn ex-data
  "Returns the data map of an ExceptionInfo, a data map thrown directly as itself,
  and nil for other values, including other throwables.

  Native runtime errors (for example from `cljn.io`) are thrown as data maps with
  a `:kind`, where the JVM throws exceptions of specific classes."
  [e]
  (cond
    (= 'clojure.lang.ExceptionInfo (__cljn-host-object-class e)) (__cljn-host-object-slot e 2)
    (map? e) e
    :else nil))

(defn ex-message
  "Returns the message of throwable `e`, or nil for other values."
  [e]
  (if (throwable? e) (__cljn-host-object-slot e 0) nil))

(defn ex-cause
  "Returns the cause of throwable `e`, or nil for other values."
  [e]
  (if (throwable? e) (__cljn-host-object-slot e 1) nil))

(defn- throwable-entry
  "The `:via` entry of `t` in `Throwable->map`: its class, message and data."
  [t]
  (cond-> {:type (if (throwable? t) (__cljn-host-object-class t) 'clojure.lang.ExceptionInfo)}
    (ex-message t) (assoc :message (ex-message t))
    (ex-data t) (assoc :data (ex-data t))))

(defn Throwable->map
  "Returns the data of throwable `o` (#1219): `:via`, one entry of `:type`,
  `:message` and `:data` per exception of the cause chain; `:trace`; `:cause`
  and `:data` of the root cause; and the `:clojure.error/phase` of `o` as
  `:phase`. Eager. Native exceptions have no frames, so `:trace` is empty and
  no entry has `:at`; a data map thrown as itself reads as an ExceptionInfo."
  [o]
  (let [via (loop [chain [] t o] (if t (recur (conj chain t) (ex-cause t)) chain))
        root (peek via)
        phase (:clojure.error/phase (ex-data o))]
    (cond-> {:via (mapv throwable-entry via) :trace []}
      (ex-message root) (assoc :cause (ex-message root))
      (ex-data root) (assoc :data (ex-data root))
      phase (assoc :phase phase))))

;; `read-from`/`reader-eof?` are native compiler primitives and the invalid-input
;; payload is a plain data map, both resolved by the native compiler, not clj-kondo.
#_{:clj-kondo/ignore [:unresolved-symbol :type-mismatch]}
(defn read
  "Reads one object from a string reader. With an options map, an exhausted
  reader yields the map's `:eof` value; without one it raises `:invalid-input`.
  Incomplete or unsupported syntax raises `:invalid-input`."
  ([reader]
   (if (reader-eof? reader) (throw {:kind :invalid-input}) (read-from reader)))
  ([options reader]
   (if (reader-eof? reader) (:eof options) (read-from reader))))

;; -- Map functions (issue #224) ---------------------------------------------

(defn get-in
  "Returns the value at the key path `ks` in nested associative `m`.

  Returns `not-found` (or nil) when a key is absent; an empty path returns `m`.
  Lookups use `get`, so they also index vectors by position."
  ([m ks] (get-in m ks nil))
  ([m ks not-found]
   (loop [m m ks ks]
     (if (empty? ks)
       m
       (if (contains? m (first ks))
         (recur (get m (first ks)) (rest ks))
         not-found)))))

(defn assoc-in
  "Associates `v` at the key path `ks` in nested associative `m`.

  Missing levels are created as maps; vectors are updated by index. The path
  must contain at least one key."
  [m [k & ks] v]
  (if ks
    (assoc m k (assoc-in (get m k) ks v))
    (assoc m k v)))

(defn update
  "Returns `m` with the value at `k` replaced by `(apply f old args)`.

  `old` is nil when `k` is absent. Supports any number of extra arguments."
  [m k f & args]
  (assoc m k (apply f (get m k) args)))

(defn update-in
  "Applies `f` with `args` to the value at the key path `ks` in nested `m`.

  Missing levels are created as maps, as `assoc-in` does."
  [m ks f & args]
  (assoc-in m ks (apply f (get-in m ks) args)))

(defn merge-with
  "Returns the maps merged left to right, combining the values of a key present
  in several maps with `(f earlier later)`; nil when every map is nil or there
  are none. Eager; a nil map is skipped."
  [f & maps]
  (when (some some? maps)
    (reduce (fn [acc m]
              (reduce (fn [merged [k v]]
                        (assoc merged k (if (contains? merged k) (f (get merged k) v) v)))
                      (or acc {})
                      m))
            maps)))

(defn- conj-merged?
  "Whether `merge` adds the next map to accumulator `acc` with `conj`, as the
  JVM does for every value: true for a vector, seq or set, which gains the map
  as an item, and for a scalar, which throws ClassCastException (#1063). Maps,
  records and deftypes keep the entry-by-entry `assoc` path."
  [acc]
  (or (vector? acc) (seq? acc) (set? acc) (number? acc) (string? acc)
      (keyword? acc) (symbol? acc) (boolean? acc)))

(defn merge
  "Returns a map with the entries of each map in `maps`, later keys winning.

  A nil map adds nothing to a map; with no non-nil map the result is nil, as
  on the JVM.
  The first non-nil map is the starting value, so the result keeps its
  metadata (#962). Eager; copies the later entries with `assoc`. A first
  vector, seq, set or scalar is `conj`ed onto, as on the JVM, so a vector gains
  the map as an item and a scalar throws ClassCastException (#1063); a later
  nil is `conj`ed onto such an accumulator too (#1060)."
  [& maps]
  (reduce (fn [acc m]
            (cond
              (and (nil? m) (not (conj-merged? acc))) acc
              (nil? acc) m
              (conj-merged? acc) (conj acc m)
              :else (reduce (fn [a k] (assoc a k (get m k))) acc (keys m))))
          nil
          maps))

(defn select-keys
  "Returns a map with the entries of `m` whose keys are in `ks`.

  Keys present with nil values are kept; absent keys are omitted. A scalar or
  set receiver throws the JVM's IllegalArgumentException of `find` (#1063)."
  [m ks]
  (require-findable m)
  (reduce (fn [acc k] (if (contains? m k) (assoc acc k (get m k)) acc)) {} ks))

(defn zipmap
  "Returns a map pairing each key of `ks` with the value at the same position of `vs`.

  Stops at the shorter collection; a repeated key keeps its last value."
  [ks vs]
  (loop [acc {} ks ks vs vs]
    (if (if (empty? ks) true (empty? vs))
      acc
      (recur (assoc acc (first ks) (first vs)) (rest ks) (rest vs)))))

(defn __cljn-reduce-kv-native
  "Internal: `reduce-kv` without `kv-reduce`, the fold of the Object
  implementation of clojure.core.protocols/IKVReduce (#1133)."
  [f init m]
  (if (vector? m)
    (loop [acc init i 0]
      (if (< i (count m))
        (let [next-acc (f acc i (nth m i))]
          (if (reduced? next-acc) (unreduced next-acc) (recur next-acc (inc i))))
        acc))
    (reduce (fn [acc k] (f acc k (get m k))) init (keys m))))

(defn reduce-kv
  "Folds `(f acc k v)` over the entries of map `m`, or the index/value pairs of a vector.

  Nil folds to `init`. Map entries follow the map's iteration order; a step
  returning `(reduced x)` stops the fold with `x`. Once clojure.core.protocols
  is loaded, a host object folds through `kv-reduce` (#1133)."
  [f init m]
  (if-let [protocols (and (__cljn-host-object? m) (deref reduce-protocols))]
    ((:kv-reduce protocols) m f init)
    (__cljn-reduce-kv-native f init m)))

(defn group-by
  "Returns a map from each value of `(f x)` to the vector of items `x` that produced it.

  Items keep their order inside each group. Eager."
  [f coll]
  (reduce (fn [acc x]
            (let [k (f x)]
              (assoc acc k (conj (get acc k []) x))))
          {}
          coll))

(defn frequencies
  "Returns a map from each distinct item of `coll` to the number of times it
  appears, as `=` compares items, so `[1 2]` and `'(1 2)` share a count. Eager;
  `nil` and an empty `coll` give `{}`, and `nil` items are counted. Builds the
  map with persistent `assoc` rather than a transient."
  [coll]
  (reduce (fn [counts x] (assoc counts x (inc (get counts x 0))))
          {}
          coll))

;; -- Sequence functions (issue #225) ------------------------------------------

(defn sequential?
  "Returns true for vectors, native seqs, including lazy seqs, and eductions
  (#885), which are sequential but not seqs, as on the JVM."
  [x] (or (vector? x) (seq? x) (eduction-object? x)))

;; JVM hashes (#1074). `__cljn-hasheq` numbers its operations as HASHEQ_* in
;; runtime/86_hasheq.c: 0 the hasheq of a scalar, 1 and 2 the ordered and
;; unordered accumulation steps, 3 Murmur3.mixCollHash and 4
;; System/identityHashCode.

(declare hash)

(defn mix-collection-hash
  "Returns the Murmur3 mix of `hash-basis` accumulated over `n` items, as the
  JVM's clojure.lang.Murmur3/mixCollHash; both are read as 32-bit ints."
  [hash-basis n]
  (__cljn-hasheq 3 hash-basis n))

(defn hash-ordered-coll
  "Returns the JVM's hash of the items of `coll` in order: `31 * h + (hash x)`
  from 1, mixed with the count. Realizes `coll`; an infinite one does not
  terminate."
  [coll]
  (loop [h 1 n 0 xs (seq coll)]
    (if xs
      (recur (__cljn-hasheq 1 h (hash (first xs))) (inc n) (next xs))
      (mix-collection-hash h n))))

(defn hash-unordered-coll
  "Returns the JVM's hash of the items of `coll` regardless of order: the sum
  of their hashes, mixed with the count."
  [coll]
  (loop [h 0 n 0 xs (seq coll)]
    (if xs
      (recur (__cljn-hasheq 2 h (hash (first xs))) (inc n) (next xs))
      (mix-collection-hash h n))))

(defn hash
  "Returns the JVM's `hash` (clojure.lang.Util/hasheq) of `x`, an int: Murmur3
  of longs, strings, keywords and symbols; Double, Character and Boolean
  `hashCode`; BigInteger `hashCode` of a BigInt beyond the long range and of a
  ratio's parts; an ordered collection hash of vectors, lists, seqs and queues
  and an unordered one of maps (over `[k v]` entries) and sets. A function
  hashes by identity. A record hashes as a map without the JVM's type mix, and
  a BigDecimal, UUID, instant or host object by the native hash, which `=`
  values share but the JVM does not give."
  [x]
  (cond
    (or (sequential? x) (= 'clojure.lang.PersistentQueue (__cljn-host-object-class x)))
    (hash-ordered-coll x)
    (record? x) (__cljn-hasheq 0 x nil)
    (or (map? x) (set? x)) (hash-unordered-coll x)
    :else (__cljn-hasheq 0 x nil)))

(defn ifn?
  "Returns true when `x` can be called, as clojure.lang.IFn: functions,
  keywords, symbols, maps, sets, vectors and vars. A record is not."
  [x]
  (instance? clojure.lang.IFn x))

(defn disj
  "Returns set `s` without the keys `ks`, keeping its kind, sort order and
  metadata; nil gives nil. Each removal rebuilds the set, O(n) as `dissoc` of
  a hash map is natively, where the JVM is O(log n)."
  ([s] s)
  ([s k]
   (if (contains? s k)
     (let [kept (into (empty s) (remove (fn [x] (= x k)) s))]
       (if (meta s) (with-meta kept (meta s)) kept))
     s))
  ([s k & ks] (reduce disj (disj s k) ks)))

(defn __cljn-lazy-seq
  "Internal: delays the body until sequence traversal and caches its result.
  The result is converted to a seq when necessary. A nested lazy seq remains
  pending until the runtime reaches it."
  [body]
  (__cljn-lazy-new (fn [] (body))))

(defn seq
  "Returns a seq of `coll`, or nil when it is empty or nil.

  Supports lists, vectors, sets, strings (their UTF-16 units, #216/#322) and maps and
  records (their `[k v]` entries, #316). A native LinkedList yields a snapshot
  of its current elements. A lazy sequence realizes its first cell
  to determine emptiness. With `--jvm-interop`, a
  Java `Iterable` yields its elements and a Java `Map` its entries as `[k v]` vectors
  (#599), read eagerly, where the JVM reads them in chunks: an infinite `Iterable`
  does not terminate."
  [coll]
  (__cljn-seq coll))

(defn rseq
  "Returns the elements of a vector, sorted map or sorted set in reverse
  order, or nil if it is empty. Sorted maps produce entry pairs. Native code
  realizes this sequence eagerly. Other values throw ExceptionInfo."
  [coll]
  (if (or (vector? coll) (sorted? coll))
    (seq (reverse coll))
    (host-unsupported "rseq" coll)))

(defn key
  "Returns the key of map entry `e`, item 0. Entries are marked two-item
  vectors natively (clojure.lang.MapEntry, #1116); unlike the JVM, which throws
  ClassCastException, a plain vector is accepted too."
  [e]
  (nth e 0))

(defn val
  "Returns the value of map entry `e`, item 1; like `key`, a plain vector is
  accepted too."
  [e]
  (nth e 1))

(defn vec
  "Returns a vector with the items of `coll`, or an empty vector for nil."
  [coll] (into [] coll))

(defn set
  "Returns a set with the distinct items of `coll`: a set argument itself without
  its metadata (a sorted set stays sorted), otherwise an eager hash set, empty for
  nil. A map yields its entries and a string its characters."
  [coll] (if (set? coll) (with-meta coll nil) (into #{} coll)))

(defn- compare-with
  "Applies comparator `c` as the JVM `AFunction.compare` does.

  A boolean result means `a` precedes `b` when true; when false, `(c b a)`
  decides between 1 and 0. Numeric results are returned unchanged."
  [c a b]
  (let [r (c a b)]
    (if (= r true)
      -1
      (if (= r false) (if (c b a) 1 0) r))))

(defn __cljn-host-comparator-0
  "`(.comparator coll)` of a sorted map or set (#1132): the function its `-by`
  constructor received, or `compare` for natural order, where the JVM returns
  its default comparator object. Other receivers throw
  `:unsupported-host-call`."
  [coll]
  (if (sorted? coll)
    (or (__cljn-sorted-comparator coll) compare)
    (host-unsupported "comparator" coll)))

(def ^:private sorted-bound-low 1)
(def ^:private sorted-bound-high 2)
(def ^:private sorted-descending 16)

(def ^:private sorted-open-low 4)
(def ^:private sorted-open-high 8)
(def ^:private sorted-require-start 32)

(defn- sorted-direction-range
  "Traverses only the requested side of `bound` under the collection comparator.
  A lower test accepts a positive comparison. A closed test accepts zero."
  [coll bound-test bound descending?]
  (let [direction (if descending? sorted-descending 0)
        lower? (bound-test 1 0)
        closed? (bound-test 0 0)
        result (if lower?
                 (__cljn-sorted-range coll bound nil
                                      (+ direction sorted-bound-low (if closed? 0 sorted-open-low)))
                 (__cljn-sorted-range coll nil bound
                                      (+ direction sorted-bound-high (if closed? 0 sorted-open-high))))]
    (if (= (boolean lower?) (not descending?)) (seq result) result)))

(defn- sorted-between-flags
  "Encodes both bounds and their inclusivity in a bounded traversal."
  [lower-test upper-test direction]
  (+ direction sorted-require-start sorted-bound-low sorted-bound-high
     (if (lower-test 0 0) 0 sorted-open-low)
     (if (upper-test 0 0) 0 sorted-open-high)))

;; The five positional arguments preserve Clojure's public range arities.
(defn subseq
  "Returns ascending entries or items within bounds under the collection's
  comparator. Bound tests are <, <=, > and >=. The native implementation
  materializes only the result, visiting O(log n + k) tree nodes."
  ([coll bound-test bound] (sorted-direction-range coll bound-test bound false))
  ([coll start-test start-key end-test end-key]
   (__cljn-sorted-range coll start-key end-key (sorted-between-flags start-test end-test 0))))

(defn rsubseq
  "Returns descending entries or items within bounds under the collection's
  comparator. Bound tests are <, <=, > and >=. The native implementation
  materializes only the result, visiting O(log n + k) tree nodes."
  ([coll bound-test bound] (sorted-direction-range coll bound-test bound true))
  ([coll start-test start-key end-test end-key]
   (__cljn-sorted-range coll start-key end-key
                        (sorted-between-flags start-test end-test sorted-descending))))

(defn __cljn-host-seq-1
  "Returns the sorted entries or set items in the requested direction, or nil
  for an empty collection. The native traversal materializes its result in O(n)."
  [coll ascending?]
  (when-not (sorted? coll) (host-unsupported "seq" coll))
  (seq (__cljn-sorted-range coll nil nil (if ascending? 0 sorted-descending))))

(defn __cljn-host-seqFrom-2
  "Returns the sorted entries or items from the inclusive bound in the
  requested direction, or nil when no key qualifies. Eager, O(log n + k)."
  [coll bound ascending?]
  (when-not (sorted? coll) (host-unsupported "seqFrom" coll))
  (seq (if ascending?
         (__cljn-sorted-range coll bound nil sorted-bound-low)
         (__cljn-sorted-range coll nil bound (+ sorted-bound-high sorted-descending)))))

(defn __cljn-host-entryKey-1
  "`(.entryKey m entry)` of a sorted map (#1132): the key of map entry `entry`.
  Other receivers throw `:unsupported-host-call`."
  [m entry]
  (if (and (sorted? m) (map? m))
    (key entry)
    (host-unsupported "entryKey" m)))

(defn __cljn-host-compare-2
  "`(.compare c a b)` of comparator function `c` (#1132), as the JVM's
  `AFunction.compare`: a boolean result orders `a` first when true and asks
  `(c b a)` when false; a number is returned unchanged. Other receivers throw
  `:unsupported-host-call`."
  [c a b]
  (if (fn? c)
    (compare-with c a b)
    (host-unsupported "compare" c)))

(defn- merge-sorted
  "Merges sorted vectors `xs` and `ys` under `c`, keeping `xs` first on ties."
  [c xs ys]
  (loop [xs xs ys ys acc []]
    (cond
      (empty? xs) (into acc ys)
      (empty? ys) (into acc xs)
      (> (compare-with c (first xs) (first ys)) 0) (recur xs (rest ys) (conj acc (first ys)))
      :else (recur (rest xs) ys (conj acc (first xs))))))

(defn- merge-sort
  "Stable merge sort of vector `v` under comparator `c`. O(n log n)."
  [c v]
  (if (< (count v) 2)
    v
    (let [mid (quot (count v) 2)]
      (merge-sorted c (merge-sort c (vec (take mid v))) (merge-sort c (vec (drop mid v)))))))

(defn sort
  "Returns the items of `coll` sorted by `compare` or comparator `c`.

  The sort is stable and eager; the result is a list, `()` when empty."
  ([coll] (sort compare coll))
  ([c coll]
   (let [v (merge-sort c (vec coll))]
     (if (empty? v) (list) (seq v)))))

(defn sort-by
  "Returns the items of `coll` sorted by `(keyfn item)`, with `compare` or `c`.

  Stable and eager, as `sort`."
  ([keyfn coll] (sort-by keyfn compare coll))
  ([keyfn c coll] (sort (fn [a b] (compare-with c (keyfn a) (keyfn b))) coll)))

(defn list*
  "Returns a seq of the leading items followed by the items of the last argument.

  The last argument is a collection or nil; `(list* nil)` is nil."
  ([args] (seq args))
  ([a args] (cons a (seq args)))
  ([a b args] (cons a (cons b (seq args))))
  ([a b c & more] (cons a (cons b (apply list* c more)))))

(defn apply
  "Calls `f` with the leading arguments followed by the items of the last
  argument, a collection or nil: `(apply f 1 [2 3])` calls `(f 1 2 3)`.

  This is `apply` as a value, as in `(map apply fs argss)` (#956); a direct
  call compiles to the same application without calling this function. Every
  item of the last argument is realized before `f` runs, so, unlike the JVM,
  an infinite seq never reaches a variadic `f`."
  ([f args] (apply f args))
  ([f a args] (apply f a args))
  ([f a b args] (apply f a b args))
  ([f a b c & more] (apply f a b c (apply list* more))))

(defn- flatten-seq
  "Returns a lazy seq of the non-sequential leaves of the collections in list
  `stack`, depth first. The explicit stack holds the unread rest of each open
  level, so deep nesting costs no native stack."
  [stack]
  (lazy-seq
    (loop [stack stack]
      (when-let [st (seq stack)]
        (if-let [s (seq (first st))]
          (let [x (first s)
                more (cons (rest s) (rest st))]
            (if (sequential? x)
              (recur (cons x more))
              (cons x (flatten-seq more))))
          (recur (rest st)))))))

(defn flatten
  "Returns a lazy seq of the non-sequential leaves of nested vectors and seqs,
  in order.

  Nil and non-sequential arguments give `()`; maps and sets are leaves. Leaves
  are realized one at a time, where the JVM's `mapcat`-based walk realizes a few
  branches ahead."
  [x]
  (if (sequential? x) (flatten-seq (list x)) (list)))

(defn- interpose-rest
  "Returns a lazy seq of `sep` before each item of `coll`."
  [sep coll]
  (lazy-seq
    (when-let [s (seq coll)]
      (cons sep (cons (first s) (interpose-rest sep (rest s)))))))

(defn- interpose-step
  "Reduces `input` into `result` with `rf`, after `sep` unless `started` (a
  volatile) shows no input came before. Stops after `sep` when it is reduced."
  [rf sep started result input]
  (if (deref started)
    (let [separated (rf result sep)]
      (if (reduced? separated) separated (rf separated input)))
    (do (vreset! started true) (rf result input))))

(defn interpose
  "Returns a lazy seq of the items of `coll` separated by `sep`; `()` when
  empty. `(interpose sep)` returns a stateful transducer that puts `sep`
  between inputs; each application to a reducing function starts afresh
  (#1350)."
  ([sep]
   (fn [rf]
     (let [started (volatile! false)]
       (fn
         ([] (rf))
         ([result] (rf result))
         ([result input] (interpose-step rf sep started result input))))))
  ([sep coll]
   (lazy-seq
     (when-let [s (seq coll)]
       (cons (first s) (interpose-rest sep (rest s)))))))

(declare __cljn-random-unit)

(defn rand
  "Returns a random double in [0, 1), or that draw multiplied by n.
  A system-seeded SplitMix64 stream is local to each thread and differs from
  the JVM's java.util.Random stream."
  ([] (__cljn-random-unit))
  ([n] (* n (__cljn-random-unit))))

(defn rand-int
  "Truncates (rand n) to an integer, as on the JVM."
  [n]
  (int (rand n)))

(defn rand-nth
  "Returns the item at a uniformly selected index in coll. Counting and
  indexing follow the collection's ordinary operations."
  [coll]
  (nth coll (rand-int (count coll))))

(defn shuffle
  "Copies coll's elements into a vector in random order using Fisher–Yates.
  Eager, with one pair of indexed updates per swap and O(n) space.
  Bootstrap transient updates may copy vector paths. The order uses rand."
  [coll]
  (let [items (transient (vec coll))]
    (loop [i (dec (count items))]
      (if (pos? i)
        (let [j (rand-int (inc i))
              a (nth items i)
              b (nth items j)]
          (assoc! items i b)
          (assoc! items j a)
          (recur (dec i)))
        (persistent! items)))))

(defn random-sample
  "Returns a filtering transducer, or a lazy sequence over coll, selecting
  each item independently when a draw from rand is below probability."
  ([probability] (filter (fn [_] (< (rand) probability))))
  ([probability coll] (filter (fn [_] (< (rand) probability)) coll)))

(defn- iteration-seq
  "Builds one cell from an accepted result and delays the next step."
  [{:keys [step somef vf kf] :as config} ret]
  (when (somef ret)
    (cons (vf ret)
          (when-some [k (kf ret)]
            (lazy-seq (iteration-seq config (step k)))))))

(defn- iteration-reduce
  "Folds step results, skipping kf once rf returns reduced."
  [{:keys [step somef vf kf initk]} rf init]
  (loop [acc init, ret (step initk)]
    (if (somef ret)
      (let [next-acc (rf acc (vf ret))]
        (cond
          (reduced? next-acc) (unreduced next-acc)
          :else (if-some [k (kf ret)]
                  (recur next-acc (step k))
                  next-acc)))
      acc)))

(defn iteration
  "Returns a Seqable and IReduceInit whose step receives a continuation token.
  Each traversal starts at initk. somef guards a result, vf selects its value,
  and kf selects the next token. Only nil ends continuation. The native
  object has its own class name and, like the JVM object, caches no traversal."
  [step & {:keys [somef vf kf initk]
           :or {somef some? vf identity kf identity}}]
  (let [config {:step step :somef somef :vf vf :kf kf :initk initk}]
    (__cljn-host-object 'clojure.core.Iteration
                        [(fn [rf acc] (iteration-reduce config rf acc))
                         (fn [] (iteration-seq config (step initk)))])))

(defn run!
  "Calls `proc` on each item of `coll`, in order, for side effects, and returns
  nil. Eager; goes through `reduce`, so a `reduced` result of `proc` stops
  it, as on the JVM (#1350)."
  [proc coll]
  (reduce (fn [_ x] (proc x)) nil coll)
  nil)

(defn partition
  "Returns a lazy seq of lists of `n` items taken every `step` items (default
  `n`) of `coll`.

  Incomplete chunks are dropped; with `pad`, a final incomplete chunk is
  completed from it (possibly still short, and kept even for a nil pad), as on
  the JVM. Realizing a chunk realizes its `n` items and skips `step` of them."
  ([n coll] (partition n n coll))
  ([n step coll]
   (lazy-seq
     (when-let [s (seq coll)]
       (let [p (take n s)]
         (when (= n (count p))
           (cons p (partition n step (drop step s))))))))
  ([n step pad coll]
   (lazy-seq
     (when-let [s (seq coll)]
       (let [p (take n s)]
         (if (= n (count p))
           (cons p (partition n step pad (drop step s)))
           (list (take n (concat p pad)))))))))

;; -- Hierarchies (#1272) ------------------------------------------------------
;; A hierarchy is the map `{:parents :ancestors :descendants}` of `make-hierarchy`,
;; each a map from a tag to its set of tags. `derive` and `underive` of two
;; arguments update the global hierarchy, which `isa?`, `parents`, `ancestors`,
;; `descendants` and multimethod dispatch read by default. Class tags are class
;; name symbols; unlike the JVM, `parents` and `ancestors` of a class list only
;; what the hierarchy derives, not its JVM superclasses.

(declare __cljn-multi-isa-hook! __cljn-multi-isa-method-key)

(defn make-hierarchy
  "Returns a new, empty hierarchy."
  []
  {:parents {} :descendants {} :ancestors {}})

;; INVARIANT: the global hierarchy, replaced by `derive` and `underive` of two
;; arguments, as the JVM's private `global-hierarchy` Var is.
;; A literal, not `(make-hierarchy)`: a program that never derives links no
;; hierarchy function (#1277).
(def ^:private global-hierarchy (atom {:parents {} :descendants {} :ancestors {}}))

(defn isa?
  "Returns true when `child` equals `parent`, is a class name symbol below the
  class `parent`, derives from `parent` in hierarchy `h` (default the global
  one), or is a vector whose items are each `isa?` the item of vector `parent`
  at the same index. Eager."
  ([child parent] (isa? @global-hierarchy child parent))
  ([h child parent]
   (or (= child parent)
       (__cljn-class-isa? child parent)
       (contains? (get (:ancestors h) child) parent)
       (and (vector? parent) (vector? child) (= (count parent) (count child))
            (every? true? (map (fn [c p] (isa? h c p)) child parent))))))

(defn parents
  "Returns the set of the immediate parents of `tag` in hierarchy `h` (default
  the global one), or nil."
  ([tag] (parents @global-hierarchy tag))
  ([h tag] (not-empty (get (:parents h) tag))))

(defn ancestors
  "Returns the set of the ancestors of `tag` in hierarchy `h` (default the
  global one), or nil."
  ([tag] (ancestors @global-hierarchy tag))
  ([h tag] (not-empty (get (:ancestors h) tag))))

(defn descendants
  "Returns the set of the descendants of `tag` in hierarchy `h` (default the
  global one), or nil."
  ([tag] (descendants @global-hierarchy tag))
  ([h tag] (not-empty (get (:descendants h) tag))))

(defn- hierarchy-closure
  "Returns relation `m` with `target` and its `targets` added to the set of
  `source` and of each of its `sources`, the step of `derive`."
  [m source sources target targets]
  (reduce (fn [ret k] (assoc ret k (reduce conj (get targets k #{}) (cons target (targets target)))))
          m
          (cons source (sources source))))

(defn- derive-new
  "Returns hierarchy `h` with `tag` deriving from `parent`, which it does not
  yet. Throws Exception for a derivation that exists through another tag or
  is cyclic, as on the JVM."
  [h tag parent]
  (let [ta (:ancestors h)
        td (:descendants h)]
    (when (contains? (ta tag) parent)
      (throw (host-throwable 'java.lang.Exception (print-str tag "already has" parent "as ancestor") nil nil)))
    (when (contains? (ta parent) tag)
      (throw (host-throwable 'java.lang.Exception (print-str "Cyclic derivation:" parent "has" tag "as ancestor") nil nil)))
    {:parents (assoc (:parents h) tag (conj (get (:parents h) tag #{}) parent))
     :ancestors (hierarchy-closure ta tag td parent ta)
     :descendants (hierarchy-closure td parent ta tag td)}))

(defn derive
  "With two arguments, makes keyword or symbol `tag` derive from `parent` in the
  global hierarchy and returns nil; both must be namespace-qualified, or `tag`
  a class name symbol. With hierarchy `h`, returns `h` with the derivation.
  Asserts the arguments and throws Exception for a cyclic derivation, as on
  the JVM."
  ([tag parent]
   (assert (namespace parent))
   (assert (or (class? tag) (and (or (keyword? tag) (symbol? tag)) (namespace tag))))
   (swap! global-hierarchy derive tag parent)
   (__cljn-multi-isa-hook! __cljn-multi-isa-method-key)
   nil)
  ([h tag parent]
   (assert (not= tag parent))
   (assert (or (keyword? tag) (symbol? tag)))
   (assert (or (keyword? parent) (symbol? parent)))
   (if (contains? (get (:parents h) tag) parent)
     h
     (derive-new h tag parent))))

(defn underive
  "With two arguments, removes the derivation of `tag` from `parent` from the
  global hierarchy and returns nil. With hierarchy `h`, returns `h` without it,
  rebuilt from the remaining parent relations."
  ([tag parent] (swap! global-hierarchy underive tag parent) nil)
  ([h tag parent]
   (if (contains? (get (:parents h) tag) parent)
     (let [remaining (assoc (:parents h) tag (disj (get (:parents h) tag) parent))]
       (reduce (fn [acc [t ps]] (reduce (fn [acc p] (derive acc t p)) acc ps))
               (make-hierarchy)
               remaining))
     h)))

(defn- hierarchy-value
  "Returns the hierarchy that `h`, a hierarchy map or a reference such as a Var
  or atom, holds now, or the global hierarchy for nil."
  [h]
  (cond
    (nil? h) @global-hierarchy
    (map? h) h
    :else @h))

(defn- prefers?
  "Whether dispatch value `x` is preferred to `y` in prefer table `table`,
  a map from a value to the set of values it is preferred to, directly or
  through the parents of either in hierarchy `h`, as the JVM's MultiFn."
  [h table x y]
  (or (contains? (get table x) y)
      (some (fn [p] (prefers? h table x p)) (parents h y))
      (some (fn [p] (prefers? h table p y)) (parents h x))))

(defn- dominates?
  "Whether dispatch value `x` wins over `y`: preferred to it or `isa?` it."
  [h table x y]
  (or (prefers? h table x y) (isa? h x y)))

(defn- best-isa-key
  "The step of `__cljn-multi-isa-key` for dispatch value `k`: the dominating
  one of `k` and the `best` so far when `dv` is `isa?` `k`."
  [h table dv best k]
  (if-not (isa? h dv k)
    best
    (let [winner (if (or (nil? best) (dominates? h table k best)) k best)]
      (when-not (dominates? h table winner k)
        (throw (ex-info "despacho ambíguo de multimethod" {:kind :ambiguous-dispatch :dispatch-value dv})))
      winner)))

(defn __cljn-multi-isa-key
  "Returns the dispatch value among `ks` that `dv` is `isa?` and that dominates
  every other such value, by prefer table `table` or by `isa?`, in the
  hierarchy that reference or hierarchy `href` holds, the global one for
  nil; nil without a match (#1272). This is multimethod dispatch after an
  exact match fails, in both engines, as the JVM's MultiFn chooses. Matches
  that neither dominates throw `{:kind :ambiguous-dispatch :dispatch-value
  dv}`, where the JVM throws IllegalArgumentException."
  [href table dv ks]
  (let [h (hierarchy-value href)]
    (reduce (fn [best k] (best-isa-key h table dv best k)) nil ks)))

;; INVARIANT: the hierarchy each multimethod with a `:hierarchy` option
;; dispatches by, a reference or a hierarchy, by multimethod ID.
(def ^:private multi-hierarchies (atom {}))

;; INVARIANT: the prefer table of each multimethod by ID, which
;; `prefer-method` fills (#1272).
(def ^:private multi-prefers (atom {}))

(defn __cljn-multi-isa-method-key
  "The runtime's hook for a multimethod call without an exact method (#1272):
  returns the dispatch value among `ks`, the dispatch values of multimethod
  number `mid`, that `dv` reaches by `isa?` in its `:hierarchy`, else the
  global one, or nil. Installed by the first `derive` into the global
  hierarchy and the first `:hierarchy` option, so dispatch without
  hierarchies does not call it."
  [mid dv ks]
  (__cljn-multi-isa-key (get @multi-hierarchies mid) (get @multi-prefers mid) dv ks))

(defn __cljn-multi-prefer!
  "Records that multimethod number `mid` prefers dispatch value `x` to `y`,
  for `(prefer-method multi x y)` (#1272), and returns nil. Unlike the JVM,
  a preference that contradicts an earlier one is not rejected."
  [mid x y]
  (swap! multi-prefers
         (fn [tables]
           (let [table (get tables mid {})]
             (assoc tables mid (assoc table x (conj (get table x #{}) y))))))
  nil)

(defn prefer-method
  "Makes multimethod `multifn` prefer dispatch value `x` to `y` when both match
  a call by hierarchy (#1272) and returns `multifn`. The analyzer lowers a call
  on a named multimethod directly; this function serves any other value, such
  as a multimethod taken from a collection (#1349), and throws
  `:unsupported-host-call` for a value that is not one. Unlike the JVM, a
  preference that contradicts an earlier one is not rejected."
  [multifn x y]
  (__cljn-multi-prefer! (multi-id "prefer-method" multifn) x y)
  multifn)

(defn get-method
  "The method multimethod `multifn` would run for dispatch value `dv`, as a
  call chooses it, or nil. The analyzer lowers a call on a named multimethod
  directly; this function serves any other value (#1349), and throws
  `:unsupported-host-call` for a value that is not one."
  [multifn dv]
  (__cljn-multi-method (multi-id "get-method" multifn) dv))

(defn __cljn-multi-hierarchy!
  "Makes multimethod number `mid` dispatch by hierarchy reference `h`, the
  value of its `:hierarchy` option (#1272), and returns nil."
  [mid h]
  (swap! multi-hierarchies assoc mid h)
  (__cljn-multi-isa-hook! __cljn-multi-isa-method-key)
  nil)

(defn partition-by
  "Returns a lazy seq of seqs of consecutive items of `coll` for which `(f item)`
  returns the same value; a change of value starts a new run. Empty or nil
  `coll` gives `()`.

  As on the JVM, each run is itself lazy, and `f` is called again on the item
  that ends a run when the next run starts."
  [f coll]
  (lazy-seq
    (when-let [s (seq coll)]
      (let [fst (first s)
            fv (f fst)
            run (cons fst (lazy-take-while (fn [x] (= fv (f x))) (next s)))]
        (cons run (partition-by f (lazy-seq (drop (count run) s))))))))

(defn juxt
  "Returns a function that applies each of `fs` to its arguments, collecting a vector."
  [& fs]
  (fn [& args] (reduce (fn [acc f] (conj acc (apply f args))) [] fs)))

(defn fnil
  "Returns `f` with nil leading arguments replaced by the given defaults.

  Supports one to three defaults; further arguments pass through."
  ([f x] (fn [a & more] (apply f (if (nil? a) x a) more)))
  ([f x y] (fn [a b & more] (apply f (if (nil? a) x a) (if (nil? b) y b) more)))
  ([f x y z]
   (fn [a b c & more]
     (apply f (if (nil? a) x a) (if (nil? b) y b) (if (nil? c) z c) more))))

(defn partial
  "Returns `f` with `args` supplied before the arguments of each later call."
  ([f] f)
  ([f & args] (fn [& more] (apply f (concat args more)))))

(defn complement
  "Returns a variadic function that calls `f` once with its arguments and
  negates the result using Clojure truthiness. Constructing the function does
  not call `f`. Errors from `f` propagate to its caller."
  [f]
  (fn [& args] (not (apply f args))))

;; -- Regular expressions (ADR-0022, #371, #372) -------------------------------
;; A java.util.regex.Pattern is a host object whose slots are [source program]:
;; the pattern string and the T_BYTES program of runtime/99_regex_*.c. The
;; `__cljn-regex-*` primitives are declared with the other runtime primitives.
;; An engine match is `[start end g0 g1 ...]`, where `start` and `end` are byte
;; cursors into the searched string: opaque values passed back only to
;; `__cljn-regex-find`, `__cljn-regex-slice` and `__cljn-regex-next`.

(declare __cljn-regex-compile __cljn-regex-find __cljn-regex-matches
         __cljn-regex-slice __cljn-regex-next __cljn-sb-to-string)

;; INVARIANT: one Pattern per regex literal site, keyed by the analyzer's
;; `"<source-id>:<offset>:pattern"`, created on first evaluation and kept for
;; the program's lifetime, so `#"x"` is identical each time it is evaluated, as
;; on the JVM. The pattern text separates the literals of one macro expansion,
;; which all carry the macro call's offset.
(def ^:private regex-literals
  "Atom of the Pattern of each evaluated regex literal, by literal site."
  (atom {}))

(defn- pattern?
  "Whether `x` is a native java.util.regex.Pattern."
  [x]
  (= 'java.util.regex.Pattern (__cljn-host-object-class x)))

(defn- compile-pattern
  "Returns a new Pattern for pattern string `source`. Throws
  java.util.regex.PatternSyntaxException, whose Portuguese message names the
  problem, its UTF-16 index and the pattern, when `source` is invalid, outside
  the ADR-0022 dialect or above its limits (the JVM message differs)."
  [source]
  (let [program (__cljn-regex-compile source)]
    (if (string? program)
      (throw (host-throwable 'java.util.regex.PatternSyntaxException
                             (str program " no padrão \"" source "\"") nil nil))
      (__cljn-host-object 'java.util.regex.Pattern [source program]))))

(defn __cljn-regex-literal
  "Internal: the Pattern of the regex literal at site `site` with text `source`,
  compiled on first evaluation; the analyzer has already validated it."
  [site source]
  (or (get (deref regex-literals) site)
      (let [p (compile-pattern source)]
        (swap! regex-literals assoc site p)
        p)))

(defn- regex-groups
  "The value of an engine match: the matched string without groups, else the
  vector of the whole match and every group (nil when unset), as re-groups."
  [m]
  (when m
    (if (= 3 (count m))
      (nth m 2)
      (subvec m 2))))

(defn- regex-operands
  "Throws `:unsupported-host-call` for `fname` unless `re` is a Pattern and `s` a
  string (the JVM throws ClassCastException or NullPointerException)."
  [fname re s]
  (when-not (pattern? re)
    (host-unsupported fname re))
  (when-not (string? s)
    (host-unsupported fname s)))

(defn- full-regex-match
  "Returns the engine match for the entire string or nil."
  [re s]
  (__cljn-regex-matches (__cljn-host-object-slot re 1) s))

(defn- native-matcher?
  "Returns true for the native Java Matcher representation."
  [value]
  (= 'java.util.regex.Matcher (__cljn-host-object-class value)))

(declare regex-resume)

(defn __cljn-host-matcher-1
  "Creates a fresh Matcher for string s. Matching starts only when requested."
  [re s]
  (regex-operands "matcher" re s)
  (__cljn-host-object 'java.util.regex.Matcher [re s nil 0]))

(defn re-matcher
  "Returns a new stateful Matcher. Searching starts at the beginning of s
  and uses the native Pattern dialect."
  [re s]
  (__cljn-host-matcher-1 re s))

(defn __cljn-host-matches-0
  "Tests the whole input and replaces the Matcher's previous match state."
  [m]
  (when-not (native-matcher? m) (host-unsupported "matches" m))
  (let [s (__cljn-host-object-slot m 1)
        match (full-regex-match (__cljn-host-object-slot m 0) s)]
    (__cljn-host-object-set! m 2 match)
    (when match
      (__cljn-host-object-set! m 3 (regex-resume s match)))
    (some? match)))

(defn __cljn-host-group-1
  "Returns numbered capture index, including 0 for the whole match.
  Unmatched optional groups return nil. Invalid state or index throws."
  [m index]
  (when-not (native-matcher? m) (host-unsupported "group" m))
  (let [match (__cljn-host-object-slot m 2)]
    (when-not match
      (throw (host-throwable 'java.lang.IllegalStateException
                             "Nenhuma correspondência encontrada" nil nil)))
    (when-not (and (java-int? index) (<= 0 index) (< index (- (count match) 2)))
      (throw (host-throwable 'java.lang.IndexOutOfBoundsException
                             (str "Grupo fora dos limites: " index) nil nil)))
    (nth match (+ 2 index))))

(defn __cljn-host-group-0
  "Returns capture 0, the previous match of the whole input."
  [m]
  (__cljn-host-group-1 m 0))

(defn- regex-search
  "The engine match of Pattern `re` in string `s` at or after cursor `from`, or
  nil, also when `from` is nil (the search is exhausted)."
  [re s from]
  (when from
    (__cljn-regex-find (__cljn-host-object-slot re 1) s from)))

(defn- regex-resume
  "The cursor after match `m` of `s` where the next search starts: its end, or
  one code point further for an empty match (nil at the end of `s`), as
  Matcher.find advances."
  [s m]
  (if (= (nth m 0) (nth m 1))
    (__cljn-regex-next s (nth m 1))
    (nth m 1)))

(defn re-pattern
  "Returns `s` when it is a Pattern, else a new Pattern compiled from string `s`
  at run time. Throws java.util.regex.PatternSyntaxException (an
  IllegalArgumentException) for a pattern that is invalid, outside the ADR-0022
  dialect, or above its limits; the JVM accepts the constructs outside the
  dialect, such as lookarounds and backreferences."
  [s]
  (cond
    (pattern? s) s
    (string? s) (compile-pattern s)
    :else (host-unsupported "re-pattern" s)))

(defn re-matches
  "Returns the match of Pattern `re` against the whole string `s`: nil, the
  matched string when `re` has no groups, else a vector of the match and each
  group (nil for a group that did not participate). Eager. Patterns follow the
  ADR-0022 subset of java.util.regex; there is no Matcher arity."
  [re s]
  (regex-operands "re-matches" re s)
  (regex-groups (full-regex-match re s)))

(defn re-groups
  "Returns the most recent match of a Matcher, with the same group shape as
  re-find. Throws IllegalStateException before a match or after exhaustion."
  [m]
  (when-not (native-matcher? m) (host-unsupported "re-groups" m))
  (let [match (__cljn-host-object-slot m 2)]
    (when-not match
      (throw (IllegalStateException. "No match found")))
    (regex-groups match)))

(defn- find-matcher
  "Searches from the Matcher's cursor and records the match and next cursor."
  [m]
  (when-not (native-matcher? m) (host-unsupported "re-find" m))
  (let [s (__cljn-host-object-slot m 1)
        match (regex-search (__cljn-host-object-slot m 0) s (__cljn-host-object-slot m 3))]
    (__cljn-host-object-set! m 2 match)
    (__cljn-host-object-set! m 3 (when match (regex-resume s match)))
    (regex-groups match)))

(defn re-find
  "Returns a leftmost-first match, shaped as re-matches, or nil. With one
  argument, advances its Matcher. With two, searches s from the start."
  ([m] (find-matcher m))
  ([re s]
   (regex-operands "re-find" re s)
   (regex-groups (regex-search re s 0))))

(defn- regex-matches-from
  "The engine matches of `re` in `s` from cursor `from`, in order, with
  Matcher.find's advance past empty matches."
  [re s]
  (loop [from 0
         acc []]
    (if-let [m (regex-search re s from)]
      (recur (regex-resume s m) (conj acc m))
      acc)))

(defn re-seq
  "Returns the successive matches of Pattern `re` in string `s`, each shaped as
  `re-find` returns it, or nil when there is none. An empty match advances the
  search by one code point. Eager natively: the JVM returns a lazy sequence."
  [re s]
  (regex-operands "re-seq" re s)
  (seq (mapv regex-groups (regex-matches-from re s))))

(defn- drop-trailing-empty
  "Vector `parts` without its trailing empty strings."
  [parts]
  (if (and (seq parts) (= "" (peek parts)))
    (recur (pop parts))
    parts))

(defn- split-taken
  "The parts of a split of `s` whose matches were taken up to cursor `index`,
  with the rest of `s` appended, trailing empty strings removed for limit 0."
  [s index parts limit]
  (let [all (conj parts (__cljn-regex-slice s index nil))]
    (if (zero? limit) (drop-trailing-empty all) all)))

(defn __cljn-regex-split
  "Internal: `clojure.string/split` of string `s` around Pattern `re` with
  `limit`, following java.util.regex.Pattern.split: at most `limit` parts when
  positive, all parts when negative, and without trailing empty strings when 0;
  a zero-width match at the start makes no leading empty part, and no match
  gives `[s]`. Returns a vector."
  [s re limit]
  (regex-operands "split" re s)
  (loop [from 0
         index 0
         parts []]
    (let [m (regex-search re s from)]
      (cond
        (nil? m) (if (= 0 index) [s] (split-taken s index parts limit))
        (and (pos? limit) (= (count parts) (dec limit)))
        (conj parts (__cljn-regex-slice s index nil))
        (and (= 0 index) (= 0 (nth m 0)) (= 0 (nth m 1))) (recur (regex-resume s m) index parts)
        :else (recur (regex-resume s m)
                     (nth m 1)
                     (conj parts (__cljn-regex-slice s index (nth m 0))))))))

(defn- replacement-error
  "Throws IllegalArgumentException with `message`, as Matcher replacement
  parsing does on the JVM."
  [message]
  (throw (host-throwable 'java.lang.IllegalArgumentException message nil nil)))

(defn- replacement-digit
  "The value of decimal digit char `c`, or nil for another char or nil."
  [c]
  (when c
    (let [code (int c)]
      (when (and (<= 48 code) (<= code 57))
        (- code 48)))))

(defn- replacement-group
  "Reads the group number of a `$` reference starting at index `i` of the
  replacement's UTF-16 units `units`, for engine match `m`: the longest digit
  run naming an existing group, as on the JVM. Returns `[group next-index]`.
  Throws IllegalArgumentException for a missing or non-digit index and for
  `${…}` (there are no named groups natively), and IndexOutOfBoundsException
  for a group the pattern lacks, as on the JVM."
  [units i m]
  (let [groups (- (count m) 3)
        at (fn [j] (get units j))]
    (cond
      (nil? (at i)) (replacement-error "Illegal group reference: group index is missing")
      (= \{ (at i)) (replacement-error "No group with name")
      (nil? (replacement-digit (at i))) (replacement-error "Illegal group reference")
      :else
      (loop [g (replacement-digit (at i))
             j (inc i)]
        (let [wider (some-> (replacement-digit (at j)) (+ (* 10 g)))]
          (cond
            (and wider (<= wider groups)) (recur wider (inc j))
            (> g groups) (throw (host-throwable 'java.lang.IndexOutOfBoundsException
                                                (str "No group " g) nil nil))
            :else [g j]))))))

(defn- append-escaped
  "Appends the code point after the backslash at index `i` of `replacement`
  (UTF-16 units `units`) to `sb`; returns the index after it. Throws
  IllegalArgumentException when the backslash ends the replacement."
  [sb replacement units i]
  (let [from (inc i)
        code (some-> (get units from) int)]
    (when-not code
      (replacement-error "character to be escaped is missing"))
    ;; 55296..56319 is U+D800..U+DBFF, a high surrogate (#399: no hex literals).
    (let [end (if (and (<= 55296 code) (<= code 56319) (< (inc from) (count units)))
                (+ from 2)
                (inc from))]
      (__cljn-sb-append sb (subs replacement from end))
      end)))

(defn- append-group
  "Appends the group named by the `$` reference at index `i` of `units` for
  engine match `m` to `sb` (nothing for an unset group); returns the index
  after the reference."
  [sb units i m]
  (let [[g j] (replacement-group units (inc i) m)
        value (nth m (+ 2 g))]
    (when value
      (__cljn-sb-append sb value))
    j))

(defn- expand-replacement
  "Appends replacement string `replacement` for engine match `m` to string
  builder `sb` with Java's rules: `$n` is group n and a backslash takes the
  next character literally. Literal runs are copied whole, so surrogate pairs
  stay intact. Returns `sb`."
  [sb replacement m]
  (let [units (vec replacement)]
    (loop [i 0
           start 0]
      (let [c (get units i)]
        (if (and c (not= c \\) (not= c \$))
          (recur (inc i) start)
          (do (__cljn-sb-append sb (subs replacement start i))
              (cond
                (nil? c) sb
                (= c \\) (let [next-i (append-escaped sb replacement units i)]
                           (recur next-i next-i))
                :else (let [next-i (append-group sb units i m)]
                        (recur next-i next-i)))))))))

(defn- replace-match
  "Appends the replacement of engine match `m` to `sb`: `replacement` expanded
  as a Java replacement string, or the string a function returns for the
  match's groups, taken literally."
  [sb replacement m]
  (if (string? replacement)
    (expand-replacement sb replacement m)
    (let [value (replacement (regex-groups m))]
      (if (string? value)
        (__cljn-sb-append sb value)
        (host-unsupported "replace" value)))))

(defn __cljn-regex-replace
  "Internal: `clojure.string/replace` (`first?` false) or `replace-first`
  (`first?` true) of Pattern `re` in string `s` by `replacement`, a Java
  replacement string or a function of the match's groups returning a string.
  Returns `s` itself when nothing matches. Eager."
  [s re replacement first?]
  (regex-operands "replace" re s)
  (let [all (regex-matches-from re s)
        ms (if first? (take 1 all) all)]
    (if (empty? ms)
      s
      (let [sb (__cljn-sb-new (+ 16 (count s)))
            index (reduce (fn [index m]
                            (__cljn-sb-append sb (__cljn-regex-slice s index (nth m 0)))
                            (replace-match sb replacement m)
                            (nth m 1))
                          0
                          ms)]
        (__cljn-sb-append sb (__cljn-regex-slice s index nil))
        (__cljn-sb-to-string sb)))))

(defn __cljn-host-pattern-0
  "`(.pattern p)`: the source string of Pattern `p`. Other receivers throw
  `:unsupported-host-call`."
  [p]
  (if (pattern? p)
    (__cljn-host-object-slot p 0)
    (host-unsupported "pattern" p)))

(defn __cljn-host-Pattern-compile-1
  "`(Pattern/compile s)`: `re-pattern` of string `s` (flags are not supported)."
  [s]
  (if (string? s)
    (compile-pattern s)
    (host-unsupported "compile" s)))

(defn __cljn-host-Pattern-quote-1
  "`(Pattern/quote s)`: a pattern string matching `s` literally, `\\Q…\\E`
  quoted with each `\\E` inside `s` escaped as on the JVM."
  [s]
  (when-not (string? s)
    (host-unsupported "quote" s))
  (str "\\Q" (__cljn-str-replace s "\\E" "\\E\\\\E\\Q") "\\E"))

;; -- java.io.File (ADR-0021, #431) ---------------------------------------------
;; A File is a host object of class `java.io.File` whose slot 0 is its path,
;; normalized as java.io.File does on Unix. Metadata members call the native
;; file-system primitives behind `cljn.io`; `str` of a File is its path
;; (runtime/90_print.c).

(defn- file-object?
  "Whether `x` is a java.io.File host object."
  [x]
  (= 'java.io.File (__cljn-host-object-class x)))

(defn- file-path
  "The path of File `f`, or `:unsupported-host-call` for `member` on another
  receiver."
  [member f]
  (if (file-object? f) (__cljn-host-object-slot f 0) (host-unsupported member f)))

(defn- file-normalize
  "`path` as java.io.File stores it on Unix: repeated slashes collapse into one
  and a trailing slash is dropped, except for the root itself."
  [path]
  (let [collapsed (__cljn-regex-replace path (re-pattern "/+") "/" false)
        n (count collapsed)]
    (if (and (> n 1) (= "/" (subs collapsed (dec n))))
      (subs collapsed 0 (dec n))
      collapsed)))

(defn- new-file
  "A File over `path`, normalized."
  [path]
  (__cljn-host-object 'java.io.File [(file-normalize path)]))

(defn __cljn-host-new-File-1
  "`(File. path)`: a File over string `path`, normalized; no I/O. A non-string
  `path` throws `:unsupported-host-call`, where the JVM throws
  NullPointerException for nil."
  [path]
  (if (string? path) (new-file path) (host-unsupported "File." path)))

(defn __cljn-host-new-File-2
  "`(File. parent child)`: a File over `child` below `parent`, a File, a string
  or nil (then `child` alone). An empty parent string resolves `child` against
  the root, as on the JVM. No I/O."
  [parent child]
  (let [base (if (file-object? parent) (__cljn-host-object-slot parent 0) parent)]
    (cond
      (not (string? child)) (host-unsupported "File." child)
      (nil? base) (new-file child)
      (not (string? base)) (host-unsupported "File." parent)
      (= "" base) (new-file (str "/" child))
      :else (new-file (str base "/" child)))))

(defn- file-split
  "`[parent name]` of normalized path `path`: parent is nil without a slash, and
  `/` for a child of the root, as java.io.File reports them."
  [path]
  (let [[_ parent child] (re-find (re-pattern "^(.*)/([^/]*)$") path)]
    (cond
      (nil? child) [nil path]
      (and (= "" parent) (= "" child)) [nil ""]
      (= "" parent) ["/" child]
      :else [parent child])))

(defn __cljn-host-getPath-0
  "`(.getPath f)`: the normalized path of File `f`."
  [f]
  (file-path "getPath" f))

(defn- file-last-name
  "The last name of File `f`'s path, `getName` on the JVM."
  [f]
  (second (file-split (file-path "getName" f))))

(defn __cljn-host-getParent-0
  "`(.getParent f)`: the path of File `f` without its last name, or nil when it
  has no parent."
  [f]
  (first (file-split (file-path "getParent" f))))

(defn __cljn-host-getAbsolutePath-0
  "`(.getAbsolutePath f)`: the path of File `f`, resolved against the process
  working directory when relative; `..` and `.` are kept, as on the JVM."
  [f]
  (let [path (file-path "getAbsolutePath" f)]
    (if (path-absolute path) path (file-normalize (str (process-cwd) "/" path)))))

(defn __cljn-host-getCanonicalPath-0
  "`(.getCanonicalPath f)`: the absolute path of File `f` with symbolic links
  resolved when it exists. A missing path is normalized lexically (`.` and `..`
  removed); the JVM still resolves the links of its existing prefix."
  [f]
  (let [absolute (__cljn-host-getAbsolutePath-0 f)]
    (if (file-exists? absolute) (real-path absolute) (path-normalize absolute))))

(defn __cljn-host-exists-0
  "`(.exists f)`: whether the path of File `f` names an existing file."
  [f]
  (file-exists? (file-path "exists" f)))

(defn __cljn-host-isDirectory-0
  "`(.isDirectory f)`: whether File `f` names an existing directory."
  [f]
  (directory? (file-path "isDirectory" f)))

(defn __cljn-host-isFile-0
  "`(.isFile f)`: whether File `f` names an existing regular file."
  [f]
  (file? (file-path "isFile" f)))

(defn- file-length
  "The size in bytes of File `f`, or 0 when it does not exist, as `length` on
  the JVM."
  [f]
  (let [path (file-path "length" f)]
    (if (file-exists? path) (file-size path) 0)))

(defn __cljn-host-lastModified-0
  "`(.lastModified f)`: the modification time of File `f` in milliseconds since
  the epoch, or 0 when it does not exist. The native value has second
  precision (a multiple of 1000); the JVM keeps the file system's precision."
  [f]
  (let [path (file-path "lastModified" f)]
    (if (file-exists? path) (* 1000 (file-modified path)) 0)))

(defn __cljn-host-delete-0
  "`(.delete f)`: deletes the file or empty directory of File `f` and returns
  whether it did; a missing path or a failure returns false, as on the JVM."
  [f]
  (let [path (file-path "delete" f)]
    (and (file-exists? path)
         (try (delete-file path) true (catch Throwable _ false)))))

(defn __cljn-host-listFiles-0
  "`(.listFiles f)`: a vector of Files for the entries of directory `f`, sorted
  by name, or nil when `f` is not a directory. The JVM returns an array in file
  system order."
  [f]
  (let [path (file-path "listFiles" f)]
    (when (directory? path)
      (mapv #(new-file (str path "/" %)) (sort (list-dir path))))))

(defn __cljn-host-File-separator
  "`File/separator`: the name separator, `/` on the supported Unix targets."
  []
  "/")

(defn __cljn-host-File-separatorChar
  "`File/separatorChar`: the name separator character, `\\/`."
  []
  \/)

;; -- Temporary files and java.nio.file (#970) ----------------------------------
;; A Path is a host object of class `sun.nio.fs.UnixPath`, as `type` names a
;; JVM path on Unix, whose slot 0 is the normalized path of its File; `str` of
;; a Path is that path (runtime/90_print.c).

(defn- temp-file-name
  "`prefix`, a random nonnegative decimal number and `suffix`: the name
  `createTempFile` gives on the JVM. The number has 60 bits of the operating
  system's entropy, where the JVM draws a full unsigned long."
  [prefix suffix]
  (let [hex (remove #{\-} (str (__cljn-random-uuid)))
        n (reduce #(+ (* %1 16) (.indexOf "0123456789abcdef" (str %2))) 0 (take 15 hex))]
    (str prefix n suffix)))

(defn- create-temp-file!
  "A new empty File named by `temp-file-name` in directory path `dir`, retrying
  while the name exists; the native runtime is single-threaded (ADR-0023), so
  no other writer races the check."
  [prefix suffix dir]
  (let [path (str dir "/" (temp-file-name prefix suffix))]
    (if (file-exists? path)
      (recur prefix suffix dir)
      (do (spit path "") (new-file path)))))

(defn __cljn-host-File-createTempFile-3
  "`(File/createTempFile prefix suffix dir)`: creates an empty file named
  `prefix`, a random number and `suffix` (`.tmp` when nil) in File `dir`, or in
  `/tmp` when nil, and returns its File. A prefix shorter than three characters
  throws IllegalArgumentException and a missing directory IOException, as on
  the JVM. The JVM reads the directory from `java.io.tmpdir`, which natively has
  no `-D` option to change."
  [prefix suffix dir]
  (let [base (if (nil? dir) "/tmp" (file-path "createTempFile" dir))]
    (cond
      (not (string? prefix)) (host-unsupported "createTempFile" prefix)
      (< (count prefix) 3)
      (throw (host-throwable 'java.lang.IllegalArgumentException
                             (str "Prefix string \"" prefix "\" too short: length must be at least 3")
                             nil nil))
      (not (directory? base))
      (throw (host-throwable 'java.io.IOException "No such file or directory" nil nil))
      :else (create-temp-file! prefix (if (nil? suffix) ".tmp" suffix) base))))

(defn __cljn-host-File-createTempFile-2
  "`(File/createTempFile prefix suffix)`: see `__cljn-host-File-createTempFile-3`
  with the default temporary directory."
  [prefix suffix]
  (__cljn-host-File-createTempFile-3 prefix suffix nil))

(defn __cljn-host-toPath-0
  "`(.toPath f)`: the Path of File `f`'s path; no I/O."
  [f]
  (__cljn-host-object 'sun.nio.fs.UnixPath [(file-path "toPath" f)]))

(defn- unix-path-of
  "The path of Path `p`, or `:unsupported-host-call` for `member` on another
  receiver."
  [member p]
  (if (= 'sun.nio.fs.UnixPath (__cljn-host-object-class p))
    (__cljn-host-object-slot p 0)
    (host-unsupported member p)))

(defn __cljn-host-toFile-0
  "`(.toFile p)`: the File of Path `p`'s path; no I/O."
  [p]
  (new-file (unix-path-of "toFile" p)))

(defn __cljn-host-Files-delete-1
  "`(Files/delete p)`: deletes the file or empty directory of Path `p` and
  returns nil. A missing path throws NoSuchFileException with the path as its
  message, as on the JVM; another failure throws the native file-system error,
  where the JVM throws a specific FileSystemException."
  [p]
  (let [path (unix-path-of "delete" p)]
    (if (file-exists? path)
      (do (delete-file path) nil)
      (throw (host-throwable 'java.nio.file.NoSuchFileException path nil nil)))))
