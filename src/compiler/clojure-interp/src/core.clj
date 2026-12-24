;; core.clj: the part of the bootstrap clojure.core written in the interpreted
;; dialect. See specs/STANDARD_LIBRARY_SCOPE.md (category C) and ADR-0005.
;; The definitions use only Rust primitives and special forms. They are eager
;; and recursive; lazy sequences are planned (phase 6+).

(ns clojure.core)

(defn identity "Returns its argument." [x] x)

(defn reduce
  "Eager left fold. Without `acc`, an empty `coll` returns `(f)` and the first
  item seeds the fold. There is no `reduced` short-circuit."
  ([f coll]
   (if (empty? coll)
     (f)
     (reduce f (first coll) (rest coll))))
  ([f acc coll]
   (if (empty? coll)
     acc
     (recur f (f acc (first coll)) (rest coll)))))

(defn reverse
  "The items of `coll` in reverse order, as a list."
  [coll]
  (reduce (fn [acc x] (cons x acc)) (list) coll))

(defn map
  "Eager map returning a list. With one collection it recurses, so the stack
  depth grows with the input; with several (#1227) it applies `f` to their
  first items, then to their second ones, until any collection is exhausted.
  Not lazy, and the transducer arity `(map f)` is not available."
  ([f coll]
   (if (empty? coll)
     (list)
     (cons (f (first coll)) (map f (rest coll)))))
  ([f c1 c2 & colls]
   (loop [cs (cons c1 (cons c2 colls)) acc []]
     (if (some empty? cs)
       (apply list acc)
       (recur (map rest cs) (conj acc (apply f (map first cs))))))))

(defn mapv
  "Eager map returning a vector, over one collection or several (#1227)."
  ([f coll]
   (reduce (fn [acc x] (conj acc (f x))) [] coll))
  ([f c1 c2 & colls]
   (vec (apply map f c1 c2 colls))))

(defn set
  "A set of the distinct items of `coll`, in first-seen order; `(set nil)` is
  `#{}` (#1227)."
  [coll]
  (apply hash-set coll))

(defn filter
  "Eager, recursive filter: a list of the items for which `pred` is truthy."
  [pred coll]
  (cond
    (empty? coll) (list)
    (pred (first coll)) (cons (first coll) (filter pred (rest coll)))
    :else (filter pred (rest coll))))

(defn remove
  "The items for which `pred` is falsey, as a list."
  [pred coll]
  (filter (fn [x] (not (pred x))) coll))

(defn take
  "A list of the first `n` items, or fewer when `coll` is shorter."
  [n coll]
  (if (if (empty? coll) true (<= n 0))
    (list)
    (cons (first coll) (take (- n 1) (rest coll)))))

(defn repeatedly
  "Calls `f` with no arguments `n` times and returns the results in order.
  This bootstrap arity builds a list eagerly. Nonpositive counts return an
  empty list without calling `f`. The unbounded JVM arity is unavailable."
  [n f]
  (loop [remaining n items (list)]
    (if (<= remaining 0)
      (reverse items)
      (recur (- remaining 1) (cons (f) items)))))

(defn repeat
  "A list of `n` copies of `x`, built eagerly; a nonpositive `n` gives an empty
  list. The unbounded JVM arity `(repeat x)` is unavailable, because the
  bootstrap has no lazy sequences (#995)."
  [n x]
  (repeatedly n (fn [] x)))

(defn mapcat
  "Eagerly concatenates `(f item)` for each item of `coll` into a list. This
  bootstrap arity takes a single collection (#995)."
  [f coll]
  (apply concat (map f coll)))

(defn interleave
  "Eagerly returns a list alternating items from two collections, starting with
  `left` and stopping at the shorter collection. This bootstrap function
  accepts exactly two inputs."
  [left right]
  (loop [xs left ys right items (list)]
    (if (or (empty? xs) (empty? ys))
      (reverse items)
      (recur (rest xs) (rest ys) (cons (first ys) (cons (first xs) items))))))

(defn drop
  "`coll` without its first `n` items."
  [n coll]
  (if (if (empty? coll) true (<= n 0))
    coll
    (recur (- n 1) (rest coll))))

(defn nth-count
  "The number of items, counted by a fold. Bootstrap helper, not in
  clojure.core."
  [coll]
  (reduce (fn [acc _] (+ acc 1)) 0 coll))

(defn last
  "The last item, or nil for an empty `coll`. Linear."
  [coll]
  (if (empty? (rest coll))
    (first coll)
    (recur (rest coll))))

(defn butlast
  "The items of `coll` without its last one, as a list, or nil when `coll` has
  at most one item. Eager and linear (#995)."
  [coll]
  (loop [xs coll acc (list)]
    (if (empty? (rest xs))
      (if (empty? acc) nil (reverse acc))
      (recur (rest xs) (cons (first xs) acc)))))

(defn nthnext
  "The seq of `coll` after its first `n` items, or nil when none remain, as
  `(seq (drop n coll))`. Eager and linear in `n` (#968)."
  [coll n]
  (loop [xs (seq coll) remaining n]
    (if (if xs (> remaining 0) false)
      (recur (next xs) (- remaining 1))
      xs)))

(defn nnext "`(next (next coll))` (#968)." [coll] (next (next coll)))

(defn zipmap
  "A map from each item of `key-coll` to the item of `val-coll` at the same
  position, stopping at the shorter collection; a repeated key keeps its last
  value. Eager (#968)."
  [key-coll val-coll]
  (loop [m {} ks (seq key-coll) vs (seq val-coll)]
    (if (if ks vs false)
      (recur (assoc m (first ks) (first vs)) (next ks) (next vs))
      m)))

(defn second "The second item, or nil." [coll] (first (rest coll)))

(defn every?
  "Whether `pred` is truthy for every item; true for an empty `coll`."
  [pred coll]
  (cond
    (empty? coll) true
    (pred (first coll)) (recur pred (rest coll))
    :else false))

(defn some
  "The first item for which `pred` is truthy, or nil. Unlike clojure.core/some,
  it returns the item, not the value of `pred`."
  [pred coll]
  (cond
    (empty? coll) nil
    (pred (first coll)) (first coll)
    :else (recur pred (rest coll))))

(defn constantly "A function of any arguments that returns `x`." [x] (fn [& _] x))

(defn inc-by
  "A function adding `n` to its argument. Bootstrap helper."
  [n]
  (fn [x] (+ x n)))

(defn sum "The sum of the items. Bootstrap helper." [coll] (reduce + 0 coll))

(defn max-of
  "The largest item; fails on an empty `coll`. Bootstrap helper."
  [coll]
  (reduce max coll))

(defn min-of
  "The smallest item; fails on an empty `coll`. Bootstrap helper."
  [coll]
  (reduce min coll))

(defn count-if
  "The number of items for which `pred` is truthy. Bootstrap helper."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (+ acc 1) acc)) 0 coll))

(defn vary-meta
  "Returns `x` with the metadata `(apply f (meta x) args)` (#994). A value that
  cannot carry metadata returns unchanged."
  [x f & args]
  (with-meta x (apply f (meta x) args)))

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn deref
  "The value of `reference`: a Var's, an atom's or volatile's, or a delay's
  or future's (#1237). A delay runs its function at the first deref and keeps
  the value. The bootstrap's futures are realized when they are created, so
  the timeout arity returns the value without waiting."
  ([reference]
   (let [thunk (__delay-thunk reference)]
     (if thunk (__realize! reference (thunk)) (__deref reference))))
  ([reference _timeout-ms _timeout-val] (deref reference)))

(defn force
  "The value of delay `x`, running it once; any other value is itself."
  [x]
  (if (delay? x) (deref x) x))

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn future-call
  "A future of `(f)`. The bootstrap calls `f` in the calling thread, as
  ADR-0030 AD8 allows, so the future is realized when it is returned."
  [f]
  (__future (f)))

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn __notify-watches
  "Calls each watch of atom `a` with its key, `a`, `old` and `value`, in the
  order they were added, as the JVM does after every change (#1237)."
  [a old value]
  (reduce (fn [_ watch] ((second watch) (first watch) a old value)) nil (__watches a))
  nil)

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn reset!
  "Sets atom `a` to `v`, notifies its watches and returns `v`."
  [a v]
  (let [old (deref a)]
    (__reset! a v)
    (__notify-watches a old v)
    v))

(defn swap!
  "Sets atom `a` to `(apply f @a args)` and returns the new value (#994). The
  bootstrap is single-threaded, so `f` runs exactly once."
  [a f & args]
  (reset! a (apply f (deref a) args)))

(defn swap-vals!
  "Sets atom `a` to `(apply f @a args)` and returns `[old new]`."
  [a f & args]
  (let [old (deref a)
        value (apply f old args)]
    (reset! a value)
    [old value]))

(defn reset-vals!
  "Sets atom `a` to `v` and returns `[old v]`."
  [a v]
  (let [old (deref a)]
    (reset! a v)
    [old v]))

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn compare-and-set!
  "Sets atom `a` to `value` when its value is `identical?` to `old`,
  notifying its watches, and returns whether it did."
  [a old value]
  (if (__compare-and-set! a old value)
    (do (__notify-watches a old value) true)
    false))

(defn vswap!
  "Sets volatile `v` to `(apply f @v args)` and returns the new value. The JVM
  defines it as a macro."
  [v f & args]
  (vreset! v (apply f (deref v) args)))

(defn memoize
  "A function that calls `f` once per distinct argument list and returns the
  cached result afterwards."
  [f]
  (let [cache (atom {})]
    (fn [& args]
      (if (contains? (deref cache) args)
        (get (deref cache) args)
        (let [result (apply f args)]
          (swap! cache assoc args result)
          result)))))

;; Collection and function helpers of build-time macros (#1070, #1072). They
;; are eager: a JVM lazy sequence is a list here.

(defn boolean "`x` coerced to a boolean: false only for nil and false (#1071)." [x]
  (if x true false))

(defn ffirst "`(first (first coll))` (#1072)." [coll] (first (first coll)))

(defn key "The key of map entry `e`, a `[key value]` vector here (#1070)." [e] (nth e 0))

(defn val "The value of map entry `e`, a `[key value]` vector here (#1070)." [e] (nth e 1))

(defn into
  "`to` with every item of `from` added by `conj`; with no arguments `[]`, with
  one `to`. The transducer arity is unavailable (#1070)."
  ([] [])
  ([to] to)
  ([to from] (reduce conj to from)))

(defn list*
  "A seq of the leading items followed by the items of the last argument; nil
  when the only argument is empty (#1070)."
  ([args] (seq args))
  ([x args] (cons x args))
  ([x y & more] (cons x (apply list* y more))))

(defn merge
  "The maps conjoined left to right, a later key replacing an earlier one; nil
  when every argument is nil or there are none (#1070)."
  [& maps]
  (when (some identity maps)
    (reduce (fn [acc m] (conj (or acc {}) m)) maps)))

(defn flatten
  "The non-sequential leaves of nested sequential collections, depth first, as
  a list; empty for a value that is not sequential (#1070)."
  [x]
  (if (sequential? x)
    (mapcat (fn [item] (if (sequential? item) (flatten item) (list item))) x)
    (list)))

(defn group-by
  "A map from each `(f item)` to the vector of the items that give it, in
  order (#1070)."
  [f coll]
  (reduce (fn [acc item]
            (let [k (f item)]
              (assoc acc k (conj (get acc k []) item))))
          {}
          coll))

(defn partial
  "A function that calls `f` with `args` followed by its own arguments (#1072)."
  [f & args]
  (fn [& more] (apply f (concat args more))))

(defn comp
  "The composition of the functions, applied right to left; `identity` with
  none (#1072)."
  ([] identity)
  ([f] f)
  ([f & fs]
   (let [g (apply comp fs)]
     (fn [& args] (f (apply g args))))))

(defn juxt
  "A function that returns the vector of the results of applying each of `fs`
  to its arguments, in order; eager, at least one function (#1123)."
  [f & fs]
  (let [all (cons f fs)]
    (fn [& args]
      (reduce (fn [acc g] (conj acc (apply g args))) [] all))))

(defn not-empty
  "`coll` when it has an element, else nil; works on any seqable (#1123)."
  [coll]
  (when (seq coll) coll))

(defn update
  "`m` with the value at `k` replaced by `(apply f (get m k) args)`; works on
  maps, nil and vectors by index, as `assoc` does (#1113)."
  [m k f & args]
  (assoc m k (apply f (get m k) args)))

(defn complement
  "A function returning the logical negation of `f` (#1072)."
  [f]
  (fn [& args] (not (apply f args))))

(defn map-indexed
  "A list of `(f index item)` for each item of `coll`, indexes from 0 (#1072)."
  [f coll]
  (loop [i 0 xs (seq coll) acc []]
    (if xs
      (recur (inc i) (next xs) (conj acc (f i (first xs))))
      (apply list acc))))

(defn filterv
  "A vector of the items for which `pred` is truthy (#1072)."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (conj acc x) acc)) [] coll))

(defn drop-while
  "The items of `coll` from the first one for which `pred` is falsey, as a
  seq; empty when there is none (#1072)."
  [pred coll]
  (loop [xs (seq coll)]
    (cond
      (nil? xs) (list)
      (pred (first xs)) (recur (next xs))
      :else xs)))

(defn take-nth
  "A list of every `n`th item of `coll`, from the first. A nonpositive `n`, an
  infinite lazy sequence on the JVM, fails here (#1072)."
  [n coll]
  (assert (pos? n) "take-nth requer passo positivo no bootstrap")
  (loop [xs (seq coll) acc []]
    (if xs
      (recur (nthnext xs n) (conj acc (first xs)))
      (apply list acc))))

;; Realizing and chunking helpers (#922). Bootstrap sequences are already
;; eager, so doall and dorun only return.

(defn doall
  "Returns `coll`, already realized in the eager bootstrap; the count `n` is
  ignored (#922)."
  ([coll] coll)
  ([_n coll] coll))

(defn dorun
  "Returns nil; bootstrap sequences are already realized (#922)."
  ([_coll] nil)
  ([_n _coll] nil))

(defn partition-all
  "A list of lists of `n` items each, starting every `step` items (default
  `n`); the last ones may be shorter. Eager; a nonpositive size or step, an
  infinite sequence on the JVM, fails here (#922)."
  ([n coll] (partition-all n n coll))
  ([n step coll]
   (assert (pos? n) "partition-all requer tamanho positivo no bootstrap")
   (assert (pos? step) "partition-all requer passo positivo no bootstrap")
   (loop [xs (seq coll) acc []]
     (if xs
       (recur (nthnext xs step) (conj acc (take n xs)))
       (apply list acc)))))

;; Transients (#1224). Build-time values are persistent and owned by one
;; macro call, so a transient is the persistent value itself, without
;; metadata, and the bang operations return the updated value, which callers
;; must use, as on the JVM. `persistent!` returns its argument, so using a
;; transient after `persistent!` does not throw as on the JVM.

(defn transient
  "The collection `coll` without its metadata, standing for its transient,
  which has none on the JVM."
  [coll]
  (with-meta coll nil))

(defn persistent!
  "The collection `coll` itself, the transient's persistent value."
  [coll]
  coll)

(defn conj!
  "`(conj coll x)`; with no arguments an empty vector, as on the JVM."
  ([] [])
  ([coll] coll)
  ([coll x] (conj coll x)))

(defn assoc!
  "`(assoc coll k v & kvs)`."
  [coll k v & kvs]
  (apply assoc coll k v kvs))

(defn dissoc!
  "`(dissoc m k & ks)`."
  [m k & ks]
  (apply dissoc m k ks))

(defn pop
  "Vector `coll` without its last element, or list `coll` without its first;
  nil for nil, and an empty one throws, as on the JVM."
  [coll]
  (cond
    (nil? coll) nil
    (vector? coll) (if (empty? coll)
                     (throw (IllegalStateException. "Can't pop empty vector"))
                     (with-meta (vec (butlast coll)) (meta coll)))
    (empty? coll) (throw (IllegalStateException. "Can't pop empty list"))
    :else (rest coll)))

(defn pop!
  "`(pop coll)`."
  [coll]
  (pop coll))

(defn disj!
  "`(disj s k & ks)`."
  [s k & ks]
  (apply disj s k ks))

(defn subvec
  "The elements of vector `v` from `start` up to `end`, the end of `v` by
  default, as a vector. Unlike the JVM, the result copies the elements."
  ([v start] (subvec v start (count v)))
  ([v start end]
   (if (and (<= 0 start) (<= start end) (<= end (count v)))
     (vec (take (- end start) (drop start v)))
     (throw (IndexOutOfBoundsException.)))))

;; Protocols (#1224). The protocol macros expand to these helpers (see
;; protocols.rs).
;; INVARIANT: a protocol is an atom of `{:name :impls}`, `:impls` a vector of
;; `[type-name methods]` in extension order, without two entries for one type,
;; and `methods` a map from method name string to fn. A reified value is a
;; map from `:clojure.core/reify` to `{protocol-name methods}`, without
;; metadata, which natives such as `get` would drop.

(defn __method-names
  "`method-map` with each key, a keyword or string, as its name string.
  Bootstrap helper of the protocol macros."
  [method-map]
  (into {} (map (fn [entry] [(name (first entry)) (second entry)]) method-map)))

(defn __protocol
  "A new protocol named `pname` in the current namespace. Bootstrap helper of
  `defprotocol`."
  [pname]
  (atom {:name (str *ns* "/" pname) :impls []}))

(defn __extend!
  "Makes `method-map` the implementation of `protocol` for the type
  `extended`, a class symbol or nil, replacing an earlier one. Bootstrap
  helper of `extend-type`, `extend-protocol` and `extend`."
  [protocol extended method-map]
  (let [tname (if (nil? extended) "nil" (str extended))
        entry [tname (__method-names method-map)]]
    (swap! protocol
           (fn [state]
             (assoc state :impls
                    (conj (vec (remove (fn [impl] (= (first impl) tname)) (:impls state)))
                          entry))))
    nil))

(defn __reify
  "A value implementing each `[protocol methods]` section. Bootstrap helper
  of `reify`."
  [& sections]
  {:clojure.core/reify
   (into {} (map (fn [section]
                   [(:name (deref (first section))) (__method-names (second section))])
                 sections))})

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn __protocol-impls
  "The method maps of protocol state `state` that apply to `x`, most specific
  first: its reified methods, then the types other than `Object`, a subclass
  before its superclass and else the type extended last first, then `Object`.
  Bootstrap helper."
  [state x]
  (let [reified (when (map? x) (get (get x :clojure.core/reify) (:name state)))
        applicable (filter (fn [impl] (__instance-of? (first impl) x)) (:impls state))
        object? (fn [impl] (contains? #{"Object" "java.lang.Object"} (first impl)))
        specific (sort-by (fn [impl] (- (__class-depth (first impl))))
                          (reverse (remove object? applicable)))]
    (concat (if reified (list reified) ())
            (map second specific)
            (map second (filter object? applicable)))))

#_{:clj-kondo/ignore [:unresolved-symbol]}
(defn __protocol-method
  "The fn of method `mname` of `protocol`, dispatching on its first argument.
  Bootstrap helper of `defprotocol`."
  [protocol mname]
  (fn [x & args]
    (let [state (deref protocol)
          found (first (filter (fn [method-map] (contains? method-map mname))
                               (__protocol-impls state x)))]
      (if found
        (apply (get found mname) x args)
        (throw (IllegalArgumentException.
                (str "No implementation of method: :" mname " of protocol: #'"
                     (:name state) " found for class: " (__class-name x))))))))

(defn satisfies?
  "Whether `x` has an implementation of `protocol`, reified or by type."
  [protocol x]
  (some? (seq (__protocol-impls (deref protocol) x))))

;; Multimethods (#1090). `defmulti` and `defmethod` expand to `__multi-fn` and
;; `__add-method` (see multimethods.rs).
;; INVARIANT: a multimethod is a fn closing over an atom of
;; `{:name :default :methods}`; called with the single argument
;; `__multi-table` it returns that atom instead of dispatching.

(def __multi-table :clojure.core/__multi-table)

(defn __multi-method
  "The method of multimethod state `state` for `dispatch-value`, else its
  default method, else nil. Bootstrap helper."
  [state dispatch-value]
  (let [table (:methods state)]
    (if (contains? table dispatch-value)
      (get table dispatch-value)
      (get table (:default state)))))

(defn __multi-call
  "Calls the method of multimethod state `state` for `args`; without one,
  throws the JVM's IllegalArgumentException. Bootstrap helper."
  [state dispatch args]
  (let [dispatch-value (apply dispatch args)
        method (__multi-method state dispatch-value)]
    (if method
      (apply method args)
      (throw (IllegalArgumentException.
              (str "No method in multimethod '" (:name state)
                   "' for dispatch value: " dispatch-value))))))

(defn __multi-fn
  "A multimethod named `mname` that dispatches on `(apply dispatch args)`;
  `default` is the dispatch value of its fallback method. Bootstrap helper
  of `defmulti`."
  [mname dispatch default]
  (let [state (atom {:name mname :default default :methods {}})]
    (fn [& args]
      (if (= args (list __multi-table))
        state
        (__multi-call (deref state) dispatch args)))))

(defn __add-method
  "Makes `method` the method of `multifn` for `dispatch-value` and returns
  `multifn`. Bootstrap helper of `defmethod`."
  [multifn dispatch-value method]
  (swap! (multifn __multi-table)
         (fn [state] (assoc state :methods (assoc (:methods state) dispatch-value method))))
  multifn)

(defn methods
  "The map of dispatch values to methods of multimethod `multifn`."
  [multifn]
  (:methods (deref (multifn __multi-table))))

(defn get-method
  "The method of `multifn` for `dispatch-value`, else its default method, else
  nil. Dispatch values compare with `=`; there are no hierarchies."
  [multifn dispatch-value]
  (__multi-method (deref (multifn __multi-table)) dispatch-value))

(defn remove-method
  "Removes the method of `multifn` for `dispatch-value` and returns `multifn`."
  [multifn dispatch-value]
  (swap! (multifn __multi-table)
         (fn [state] (assoc state :methods (dissoc (:methods state) dispatch-value))))
  multifn)

;; Set, partition and tree helpers that macros call while they expand (#1221).

(defn disj
  "The set `s` without the keys `ks`; `(disj nil k)` is nil. Interpreter sets
  keep insertion order (#1221)."
  ([s] s)
  ([s & ks]
   (when s
     (let [gone (set ks)] (set (remove #(contains? gone %) s))))))

(defn partition-by
  "A list of lists, one per run of consecutive items of `coll` for which `f`
  returns the same value. Eager, unlike the JVM's lazy sequence (#1221)."
  [f coll]
  (loop [xs (seq coll) runs [] run [] run-key nil]
    (if xs
      (let [x (first xs) k (f x)]
        (if (or (empty? run) (= k run-key))
          (recur (next xs) runs (conj run x) k)
          (recur (next xs) (conj runs (apply list run)) [x] k)))
      (apply list (if (empty? run) runs (conj runs (apply list run)))))))

(defn tree-seq
  "The nodes of the tree at `root` in depth-first pre-order: `children` gives
  the children of each node for which `branch?` is true. Eager, unlike the
  JVM's lazy sequence (#1221)."
  [branch? children root]
  (loop [stack (list root) nodes []]
    (if (seq stack)
      (let [node (first stack)
            more (rest stack)]
        (recur (if (branch? node) (concat (children node) more) more)
               (conj nodes node)))
      (apply list nodes))))

;; -- Sorting (#1233) --------------------------------------------------------

(defn __comparator-order
  "The order of `a` and `b` under comparator `cmp`, as the JVM calls a Clojure
  function used as a `java.util.Comparator`: a true result orders `a` first, a
  false one asks `(cmp b a)` for 1 or 0, and a number is truncated to an int."
  [cmp a b]
  (let [r (cmp a b)]
    (cond (true? r) -1
          (false? r) (if (cmp b a) 1 0)
          :else (int r))))

(defn __merge-sorted
  "The items of the sorted collections `xs` and `ys`, merged by `order`. On a
  tie the item of `xs` comes first, which keeps the sort stable."
  [order xs ys]
  (loop [xs (seq xs) ys (seq ys) out []]
    (cond (nil? xs) (into out ys)
          (nil? ys) (into out xs)
          (pos? (order (first xs) (first ys))) (recur xs (next ys) (conj out (first ys)))
          :else (recur (next xs) ys (conj out (first xs))))))

(defn __merge-sort
  "The vector `v` sorted by `order`, a stable merge sort: O(n log n)
  comparisons and a recursion depth of log2 n."
  [order v]
  (if (< (count v) 2)
    v
    (let [half (quot (count v) 2)]
      (__merge-sorted order
                      (__merge-sort order (vec (take half v)))
                      (__merge-sort order (vec (drop half v)))))))

(defn sort
  "The items of `coll` ordered by `compare`, or by comparator `cmp`: a function
  that returns a number, as `compare` does, or a boolean, as `<` does. Returns
  a seq, `()` for an empty `coll`. Eager and stable, as the JVM's
  `java.util.Arrays/sort`. Unlike the JVM, the result does not carry the
  metadata of `coll`."
  ([coll] (sort compare coll))
  ([cmp coll]
   (let [sorted (__merge-sort (fn [a b] (__comparator-order cmp a b)) (vec coll))]
     (if (empty? sorted) (list) (seq sorted)))))

(defn sort-by
  "The items of `coll` ordered by `(keyfn item)`, compared with `compare` or
  with comparator `cmp`, as `sort` orders them. `keyfn` runs on both items of
  every comparison. Eager and stable."
  ([keyfn coll] (sort-by keyfn compare coll))
  ([keyfn cmp coll] (sort (fn [a b] (cmp (keyfn a) (keyfn b))) coll)))

(defn macroexpand-1
  "The form one expansion of the macro call `form` yields, or `form` itself.
  The reflective form of the same name does the work; this definition makes
  it a value, for `map` or `comp` (#1153)."
  [form]
  (macroexpand-1 form))

(defn macroexpand
  "`form` expanded with `macroexpand-1` until its head is not a macro. A
  value for the reflective form of the same name (#1153)."
  [form]
  (macroexpand form))
