;; Compiler-owned native `clojure.core.reducers` namespace (issue #1217).
;;
;; Embedded like `clojure.walk`: `(:require [clojure.core.reducers :as r])`
;; resolves offline to this file. A reducer is a deftype extending
;; `clojure.core.protocols/CollReduce` that wraps the reducing function of
;; the collection it transforms, so `reduce`, `into` and `r/reduce` fold it
;; eagerly without building intermediate sequences. `r/fold` goes through the
;; `CollFold` protocol.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - `fold` is sequential: there is no fork/join pool (#56), so `combinef` is
;;   called only to build the initial value and `n` is ignored. Results match
;;   the JVM whenever `combinef` and `reducef` form the monoid `fold` requires;
;; - `cat` and `foldcat` build vectors instead of `ArrayList` or `Cat` trees,
;;   and `append!` is `conj`. They print as the JVM's small results do;
;; - `fold` over a map passes the key and the value to `reducef`, as on the
;;   JVM, but no map is split;
;; - views are `Reducer` and `Folder` deftype values, not reified objects.
;; Errors raised by the reducing functions propagate unchanged.
(ns clojure.core.reducers
  (:refer-clojure :exclude [reduce map mapcat filter remove take take-while drop flatten cat])
  (:require [clojure.core.protocols :as p]))

(defprotocol CollFold
  "Folds a collection with a combining and a reducing function."
  (coll-fold [coll n combinef reducef]
    "Folds `coll` with `reducef` from `(combinef)`. Sequential here: `n` is
    ignored and the collection is never split."))

(defn reduce
  "Reduces `coll` with `f` from `init`, or from `(f)` when no `init` is given.
  A map is reduced through `reduce-kv`, so `f` receives the accumulator, the
  key and the value, as on the JVM. Eager; stops at a `reduced` value."
  ([f coll] (reduce f (f) coll))
  ([f init coll]
   (if (map? coll)
     (reduce-kv f init coll)
     (p/coll-reduce coll f init))))

(extend-protocol CollFold
  nil
  (coll-fold [_ _ combinef _] (combinef))
  Object
  (coll-fold [coll _ combinef reducef] (reduce reducef (combinef) coll)))

(deftype Reducer [coll xf]
  p/CollReduce
  (coll-reduce [this f1] (p/coll-reduce this f1 (f1)))
  (coll-reduce [_ f1 init] (p/coll-reduce coll (xf f1) init)))

(deftype Folder [coll xf]
  p/CollReduce
  (coll-reduce [_ f1] (p/coll-reduce coll (xf f1) (f1)))
  (coll-reduce [_ f1 init] (p/coll-reduce coll (xf f1) init))
  CollFold
  (coll-fold [_ n combinef reducef] (coll-fold coll n combinef (xf reducef))))

(defn reducer
  "A reducible view of `coll` whose reducing function is first transformed by
  `xf`. Reducing it reduces `coll` with `(xf f)`; nothing is computed until
  then. The view is not foldable: `r/fold` reduces it sequentially."
  [coll xf]
  (->Reducer coll xf))

(defn folder
  "A reducible and foldable view of `coll` whose reducing function is first
  transformed by `xf`, like [[reducer]]. `r/fold` folds `coll` with
  `(xf reducef)`."
  [coll xf]
  (->Folder coll xf))

(defn- preserving-reduced
  "Wraps the step `f1` so an early `reduced` result survives an inner reduce."
  [f1]
  (fn [ret v]
    (let [x (f1 ret v)]
      (if (reduced? x) (reduced x) x))))

(defn map
  "A foldable view of `coll` with `f` applied to each item; with only `f`, a
  function from a collection to that view. Lazy until reduced; a map's entries
  reach `f` as `[k v]` pairs, or as `k` and `v` through `r/reduce`."
  ([f] (fn [coll] (map f coll)))
  ([f coll]
   (folder coll (fn [f1]
                  (fn ([] (f1))
                    ([ret v] (f1 ret (f v)))
                    ([ret k v] (f1 ret (f k v))))))))

(defn mapcat
  "A foldable view of `coll` with the items of each `(f item)` concatenated;
  with only `f`, a function from a collection to that view. An early
  `reduced` inside one result stops the whole reduction."
  ([f] (fn [coll] (mapcat f coll)))
  ([f coll]
   (folder coll (fn [f1]
                  (let [step (preserving-reduced f1)]
                    (fn ([] (f1))
                      ([ret v] (clojure.core/reduce step ret (f v)))
                      ([ret k v] (clojure.core/reduce step ret (f k v)))))))))

(defn filter
  "A foldable view of the items of `coll` for which `pred` is truthy; with
  only `pred`, a function from a collection to that view."
  ([pred] (fn [coll] (filter pred coll)))
  ([pred coll]
   (folder coll (fn [f1]
                  (fn ([] (f1))
                    ([ret v] (if (pred v) (f1 ret v) ret))
                    ([ret k v] (if (pred k v) (f1 ret k v) ret)))))))

(defn remove
  "A foldable view of the items of `coll` for which `pred` is falsey; with
  only `pred`, a function from a collection to that view."
  ([pred] (fn [coll] (remove pred coll)))
  ([pred coll] (filter (complement pred) coll)))

(defn flatten
  "A foldable view of the non-sequential leaves of the nested sequential
  collections of `coll`, in depth-first order; with no argument, a function
  from a collection to that view."
  ([] (fn [coll] (flatten coll)))
  ([coll]
   (folder coll (fn [f1]
                  (fn ([] (f1))
                    ([ret v]
                     (if (sequential? v)
                       (p/coll-reduce (flatten v) f1 ret)
                       (f1 ret v))))))))

(defn take-while
  "A reducible view of the leading items of `coll` for which `pred` is
  truthy; the reduction stops at the first other item. With only `pred`, a
  function from a collection to that view."
  ([pred] (fn [coll] (take-while pred coll)))
  ([pred coll]
   (reducer coll (fn [f1]
                   (fn ([] (f1))
                     ([ret v] (if (pred v) (f1 ret v) (reduced ret))))))))

(defn take
  "A reducible view of the first `n` items of `coll`; the reduction stops
  after them. Each reduction counts afresh. With only `n`, a function from a
  collection to that view."
  ([n] (fn [coll] (take n coll)))
  ([n coll]
   (reducer coll (fn [f1]
                   (let [left (atom n)]
                     (fn ([] (f1))
                       ([ret v]
                        (if (neg? (swap! left dec)) (reduced ret) (f1 ret v)))))))))

(defn drop
  "A reducible view of the items of `coll` after the first `n`. Each
  reduction counts afresh. With only `n`, a function from a collection to that
  view."
  ([n] (fn [coll] (drop n coll)))
  ([n coll]
   (reducer coll (fn [f1]
                   (let [left (atom n)]
                     (fn ([] (f1))
                       ([ret v]
                        (if (neg? (swap! left dec)) (f1 ret v) ret))))))))

(defn fold
  "Folds `coll` with `reducef`, combining partial results with `combinef`
  (default `reducef`), which must also give the identity when called with no
  arguments. Sequential: `n` (default 512) is accepted and ignored, and the
  result is `(r/reduce reducef (combinef) coll)`. Eager."
  ([reducef coll] (fold reducef reducef coll))
  ([combinef reducef coll] (fold 512 combinef reducef coll))
  ([n combinef reducef coll] (coll-fold coll n combinef reducef)))

(defn cat
  "The concatenation of the vectors `left` and `right`; with no arguments an
  empty vector, and with one, a `combinef` for [[fold]] that builds the empty
  value with `ctor`. Builds vectors, not the JVM's `Cat` trees."
  ([] [])
  ([ctor]
   (fn ([] (ctor))
     ([left right] (cat left right))))
  ([left right]
   (cond (zero? (count left)) right
         (zero? (count right)) left
         :else (into left right))))

(defn append!
  "Adds `x` to the end of the vector `acc` and returns the new vector; the
  JVM version mutates an `ArrayList` instead."
  [acc x]
  (conj acc x))

(defn foldcat
  "A vector of the items of the reducible `coll`, built with [[fold]],
  [[cat]] and [[append!]]. Eager."
  [coll]
  (fold cat append! coll))

(defn monoid
  "A `combinef` for [[fold]] that combines two results with `op` and builds
  the identity with `ctor`."
  [op ctor]
  (fn ([] (ctor))
    ([a b] (op a b))))
