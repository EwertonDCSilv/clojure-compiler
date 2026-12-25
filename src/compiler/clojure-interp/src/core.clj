;; core.clj: the part of the bootstrap clojure.core written in the interpreted
;; dialect. See specs/STANDARD_LIBRARY_SCOPE.md (category C) and ADR-0005.
;; The definitions use only Rust primitives and special forms. They are eager
;; and recursive; lazy sequences are planned (phase 6+).

(ns clojure.core)

;; Rust natives and special forms of the interpreter that the definitions
;; below call. The declaration names them for clj-kondo; it defines nothing,
;; so each name keeps the native or form (protocol helpers #1224 and #1267,
;; references #1237, lazy seqs #1198, queues #1247).
(declare __class-depth __class-name __instance-of? __implements? __compare-and-set!
         __cljn-multi-isa-key
         __delay-thunk __deref __future __realize! __reset! __watches
         __cljn-lazy-non-empty __cljn-host-object-class __cljn-queue-pop)

(defn identity "Returns its argument." [x] x)

(defn reduce
  "Bootstrap seed: an eager left fold without the `reduced` short-circuit,
  which the bootstrap's own loading (strings, walk) needs before the
  compiled core's tranche replaces it with the full `reduce` (#1199)."
  ([f coll]
   (if (empty? coll)
     (f)
     (reduce f (first coll) (rest coll))))
  ([f acc coll]
   (if (empty? coll)
     acc
     (recur f (f acc (first coll)) (rest coll)))))

(defn filter
  "Returns a lazy seq of the items of `coll` for which `pred` is truthy;
  `(filter pred)` returns a transducer. Realizing a cell calls `pred` on the
  items up to the next match, one at a time, without the JVM's chunks. The
  compiled core's `filter` uses a runtime native, so the interpreter keeps
  this definition (#1198)."
  ([pred]
   (fn [rf]
     (fn
       ([] (rf))
       ([result] (rf result))
       ([result input] (if (pred input) (rf result input) result)))))
  ([pred coll]
   (lazy-seq
     (loop [s (seq coll)]
       (when s
         (let [x (first s)]
           (if (pred x)
             (cons x (filter pred (rest s)))
             (recur (next s)))))))))

(defn iterate
  "Returns the infinite seq of `x`, `(f x)`, `(f (f x))` and so on; each item
  is computed when its cell is first read and kept, and `next` does not
  compute the next item, as on the JVM. The compiled core's
  `iterate` is a runtime object, so the interpreter keeps this definition
  (#1198)."
  [f x]
  (cons x (__cljn-lazy-non-empty (fn [] (iterate f (f x))))))

(defn repeat
  "`(repeat x)` returns the infinite lazy seq of `x`; `(repeat n x)` a list of
  `n` copies, empty for a nonpositive `n`. The compiled core's `repeat` is a
  runtime object, so the interpreter keeps this definition (#1198)."
  ([x] (__cljn-lazy-non-empty (fn [] (cons x (repeat x)))))
  ([n x]
   (loop [i n acc (list)]
     (if (pos? i)
       (recur (dec i) (cons x acc))
       acc))))

(defn reverse
  "The items of `coll` in reverse order, as a list."
  [coll]
  (reduce (fn [acc x] (cons x acc)) (list) coll))

(defn set
  "A set of the distinct items of `coll`, in the JVM hash order (#1201);
  `(set nil)` is `#{}` (#1227)."
  [coll]
  (apply hash-set coll))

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

(defn nnext "`(next (next coll))` (#968)." [coll] (next (next coll)))

(defn second "The second item, or nil." [coll] (first (rest coll)))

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

(defn future-call
  "A future of `(f)`. The bootstrap calls `f` in the calling thread, as
  ADR-0030 AD8 allows, so the future is realized when it is returned."
  [f]
  (__future (f)))

(defn __notify-watches
  "Calls each watch of atom `a` with its key, `a`, `old` and `value`, in the
  order they were added, as the JVM does after every change (#1237)."
  [a old value]
  (reduce (fn [_ watch] ((second watch) (first watch) a old value)) nil (__watches a))
  nil)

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
  "Bootstrap seed: `to` with every item of `from` added by `conj`, which the
  compiled core's tranche replaces (#1199)."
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

(defn filterv
  "A vector of the items for which `pred` is truthy (#1072)."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (conj acc x) acc)) [] coll))

;; Realizing and chunking helpers (#922). Bootstrap sequences are already
;; eager, so doall and dorun only return.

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
  "Vector `coll` without its last element, list `coll` without its first and
  PersistentQueue `coll` without its front; nil for nil. An empty vector or
  list throws and an empty queue is returned unchanged, as on the JVM."
  [coll]
  (cond
    (nil? coll) nil
    (= 'clojure.lang.PersistentQueue (__cljn-host-object-class coll)) (__cljn-queue-pop coll)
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

(defn __extend-computed!
  "Extends `protocol` with `method-map` for class value `extended`, computed
  at run time, such as `(class x)` (#1355). A class of functions extends
  nothing: each JVM function has its own class, which reaches no other
  function, while every function here shares one, as in compiled code.
  Bootstrap helper of `extend-type`, `extend-protocol` and `extend`."
  [protocol extended method-map]
  (when-not (contains? #{'clojure.lang.AFunction 'clojure.lang.AFn
                         'clojure.lang.IFn 'clojure.lang.Fn}
                       extended)
    (__extend! protocol extended method-map)))

(defn __reify
  "A value implementing each `[protocol methods]` section. Bootstrap helper
  of `reify`."
  [& sections]
  {:clojure.core/reify
   (into {} (map (fn [section]
                   [(:name (deref (first section))) (__method-names (second section))])
                 sections))})

(defn __protocol-impls
  "The method maps of protocol state `state` that apply to `x`, most specific
  first: its reified methods, then the types other than `Object`, a protocol
  interface the type of `x` implements inline among them, `Class` first for
  a class value (#1349), then its own class, such as a record's (#1267),
  then a subclass before its
  superclass and else the type extended last first, then `Object`.
  Bootstrap helper."
  [state x]
  (let [reified (when (map? x) (get (get x :clojure.core/reify) (:name state)))
        applicable (filter (fn [impl] (or (__instance-of? (first impl) x)
                                          (__implements? (first impl) x)))
                           (:impls state))
        object? (fn [impl] (contains? #{"Object" "java.lang.Object"} (first impl)))
        own (__class-name x)
        ;; A class value is a Class before it is a Symbol (#1349).
        class-impl? (fn [tname] (and (symbol? x) (contains? #{"Class" "java.lang.Class"} tname)))
        depth (fn [tname] (cond (class-impl? tname) Long/MAX_VALUE
                                (= tname own) (dec Long/MAX_VALUE)
                                :else (__class-depth tname)))
        specific (sort-by (fn [impl] (- (depth (first impl))))
                          (reverse (remove object? applicable)))]
    (concat (if reified (list reified) ())
            (map second specific)
            (map second (filter object? applicable)))))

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
;; `{:name :default :hierarchy :prefers :methods}`; called with the single argument
;; `__multi-table` it returns that atom instead of dispatching.
;; Hierarchy dispatch (#1272) uses the compiled core's `isa?` through
;; `__cljn-multi-isa-key`, once the compiled core's `derive` or a
;; `:hierarchy` option has activated it, as the native runtime's isa hook.

(def __multi-table :clojure.core/__multi-table)

;; INVARIANT: true once a hierarchy exists that dispatch must consult.
(def __multi-isa-active (atom false))

(defn __cljn-multi-isa-hook!
  "Activates hierarchy dispatch; `_hook` is the native runtime's chooser,
  which the interpreter does not need. Called by the compiled core's
  `derive` and `__cljn-multi-hierarchy!` (#1272). Bootstrap helper."
  [_hook]
  (reset! __multi-isa-active true)
  nil)

(defn __multi-method
  "The method of multimethod state `state` for `dispatch-value`: the exact
  one, else the one of the dispatch value it reaches by `isa?` in its
  hierarchy once hierarchy dispatch is active (#1272) or for a class name
  symbol, which reaches its superclasses and interfaces as in the native
  runtime (#1305), else its default method, else nil. Bootstrap helper."
  [state dispatch-value]
  (let [table (:methods state)]
    (if (contains? table dispatch-value)
      (get table dispatch-value)
      (let [k (when (or (deref __multi-isa-active) (symbol? dispatch-value))
                (__cljn-multi-isa-key (:hierarchy state) (:prefers state)
                                      dispatch-value (keys table)))]
        (get table (if (nil? k) (:default state) k))))))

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
  `default` is the dispatch value of its fallback method and `hierarchy` the
  reference of its `:hierarchy` option, or nil for the global hierarchy.
  Bootstrap helper of `defmulti`."
  [mname dispatch default hierarchy]
  (when (some? hierarchy) (__cljn-multi-isa-hook! nil))
  (let [state (atom {:name mname :default default :hierarchy hierarchy :methods {}
                     :dispatch dispatch})]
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
  "The method of `multifn` for `dispatch-value` as a call would choose it: the
  exact one, then by hierarchy (#1272), else its default method, else nil."
  [multifn dispatch-value]
  (__multi-method (deref (multifn __multi-table)) dispatch-value))

(defn __cljn-host-getMethod-1
  "`(.getMethod multifn dv)`: the method `get-method` chooses (#1347).
  Bootstrap counterpart of the compiled core's member function."
  [multifn dv]
  (get-method multifn dv))

(defn __cljn-host-dispatchFn-0
  "`(.dispatchFn multifn)`: the dispatch function of `multifn` (#1347).
  Bootstrap counterpart of the compiled core's member function."
  [multifn]
  (:dispatch (deref (multifn __multi-table))))

(defn prefer-method
  "Makes `multifn` prefer dispatch value `x` to `y` when both match a call
  by hierarchy (#1272) and returns `multifn`. Unlike the JVM, a contradicting
  earlier preference is not rejected."
  [multifn x y]
  (swap! (multifn __multi-table)
         (fn [state]
           (let [table (:prefers state)]
             (assoc state :prefers (assoc table x (conj (get table x #{}) y))))))
  multifn)

(defn remove-method
  "Removes the method of `multifn` for `dispatch-value` and returns `multifn`."
  [multifn dispatch-value]
  (swap! (multifn __multi-table)
         (fn [state] (assoc state :methods (dissoc (:methods state) dispatch-value))))
  multifn)

;; Set, partition and tree helpers that macros call while they expand (#1221).

(defn disj
  "The set `s` without the keys `ks`; `(disj nil k)` is nil. Interpreter sets
  keep the JVM hash order (#1201)."
  ([s] s)
  ([s & ks]
   (when s
     (let [gone (set ks)] (set (remove #(contains? gone %) s))))))

(defn partition-by
  "A list of lists, one per run of consecutive items of `coll` for which `f`
  returns the same value. Eager, unlike the JVM's lazy sequence (#1221); a
  build session replaces it with the compiled core's lazy `partition-by`
  (#1285)."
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
  JVM's lazy sequence (#1221); a build session replaces it with the compiled
  core's lazy `tree-seq` (#1285)."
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

(defn instance?
  "Whether `x` is an instance of class `c`. The reflective form of the same
  name does the work; this definition makes it a value, for `partial` or
  `map` (#1280)."
  [c x]
  (instance? c x))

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

(defn install-timestamp-print!
  "Does nothing: the bootstrap printer already prints a java.sql.Timestamp
  as the `#inst` literal the compiled core's installer sets up (#1280,
  #1351). Bootstrap counterpart of that installer, which
  `(Timestamp. millis)` calls."
  []
  nil)

(defmulti print-method
  "Writes the printed form of `x` to the writer `writer`; returns nil.
  Dispatches on `(class x)`, as the compiled core's multimethod, so a
  program's `defmethod`, `prefer-method` and explicit calls work (#1349).
  The `:default` method prints `x` with `pr`. Unlike the compiled core and
  the JVM, the bootstrap printer does not call it: `pr` and `str` of a value
  ignore its methods (#1357)."
  (fn [x _writer] (class x)))

(defmethod print-method :default [x writer]
  (binding [*out* writer] (pr x))
  nil)

(def __array-classes
  "The JVM binary names of the array classes `Class/forName` finds, as the
  compiled build's class table holds them (#1355)."
  #{"[B" "[C" "[D" "[F" "[I" "[J" "[S" "[Z" "[Ljava.lang.Object;"})

(defn __cljn-class-names
  "The class table that `Class/forName` calls receive in compiled code; empty
  here, since the bootstrap interpreter finds classes by name (#1355)."
  []
  {})

(defn __class-for-name
  "The class value of class name string `class-name`: an array class of
  `__array-classes` as its binary name symbol, else the class `resolve`
  finds for the name when that is its full name, so \"String\" is no class.
  Throws ClassNotFoundException with the name otherwise, as on the JVM
  (#1355). Bootstrap helper of `Class/forName`."
  [class-name]
  (if (contains? __array-classes class-name)
    (symbol class-name)
    (let [found (resolve (symbol class-name))]
      (if (and (symbol? found) (= (name found) class-name))
        found
        (throw (ClassNotFoundException. class-name))))))

(defn __cljn-host-Class-forName-1
  "`(Class/forName name)` with the compiled build's table `_classes`, which
  the bootstrap interpreter does not need (#1355)."
  [class-name _classes]
  (__class-for-name class-name))

(defn __cljn-host-Pattern-compile-1
  "`(Pattern/compile s)`: the interpreter's regex of string `s`, as
  `re-pattern` makes it, so `instance?`, `re-find` and the Pattern members
  see a Pattern; the compiled core builds a host object instead (#1281)."
  [s]
  (re-pattern s))

(defn __cljn-host-Class-forName-3
  "`(Class/forName name initialize loader)`: `(Class/forName name)` (#1355)."
  [class-name _initialize _loader _classes]
  (__class-for-name class-name))
