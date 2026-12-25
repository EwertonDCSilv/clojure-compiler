;; clojure.core.rrb-vector: the public API of core.rrb-vector 0.1.2 over the
;; native persistent vectors (#1302).
;;
;; Responsibility: `catvec`, `subvec`, `vector`, `vec` and `vector-of`, the
;; entry points fipp's deque and puget use. The JVM library builds RRB trees
;; from the internals of clojure.core's vector (`VecNode`, `ArrayManager`,
;; `PersistentVector$Node`), which native code does not have, so this
;; compiler-owned namespace is embedded and resolved ahead of any source root
;; (ADR-0013 §8), in place of the library's source.
;;
;; Loading: `(:require [clojure.core.rrb-vector :as rrb])` in `build` and in the
;; bootstrap interpreter.
;;
;; Error contract: `vector-of` with a type keyword other than the JVM's throws
;; IllegalArgumentException, where the JVM's throws NullPointerException; the
;; other functions throw as the clojure.core functions they call.
;;
;; Relation to the runtime: every result is a native persistent vector, equal
;; to the JVM's RRB vector but not an RRB tree, so `catvec` copies its later
;; operands, in O(m) for m copied items, and `subvec` copies its range, in
;; O(end - start), where the JVM's take O(log n).

(ns clojure.core.rrb-vector
  (:refer-clojure :exclude [vector vector-of vec subvec]))

(defn catvec
  "Returns the concatenation of vectors `v1` ... `vn`, a vector. Eager: each
  later operand is copied onto the first, in time linear in the copied items,
  where the JVM's RRB concatenation takes logarithmic time. With no argument
  returns `[]`; with one returns it."
  ([] [])
  ([v1] v1)
  ([v1 v2] (into v1 v2))
  ([v1 v2 v3] (-> v1 (into v2) (into v3)))
  ([v1 v2 v3 v4] (-> v1 (into v2) (into v3) (into v4)))
  ([v1 v2 v3 v4 & vn] (reduce into (catvec v1 v2 v3 v4) vn)))

(defn subvec
  "Returns a new vector of the items of vector `v` from `start` (inclusive) to
  `end` (exclusive, default its count). Eager: the range is copied, so the
  result holds none of the other items, as the JVM's; it takes time linear in
  the range, where the JVM's takes logarithmic time. Out-of-range indices
  throw as clojure.core/subvec."
  ([v start] (subvec v start (count v)))
  ([v start end] (into [] (clojure.core/subvec v start end))))

(defn vector
  "Returns a vector of the arguments, as clojure.core/vector."
  [& xs]
  (into [] xs))

(defn vec
  "Returns a vector of the items of `coll`: `coll` itself when it is a vector,
  otherwise a new one, as clojure.core/vec."
  [coll]
  (if (vector? coll) coll (clojure.core/vec coll)))

(def ^:private vector-of-types
  "The type keywords `vector-of` accepts, as on the JVM."
  #{:object :int :long :float :double :byte :short :char :boolean})

(defn vector-of
  "Returns a vector of `xs` for element type keyword `t`, one of `:object`,
  `:int`, `:long`, `:float`, `:double`, `:byte`, `:short`, `:char` and
  `:boolean`. Unlike the JVM, the items are stored as given, not coerced to the
  primitive type. Another `t` throws IllegalArgumentException, where the JVM
  throws NullPointerException."
  [t & xs]
  (when-not (contains? vector-of-types t)
    (throw (IllegalArgumentException. (str "Unrecognized type " t))))
  (into [] xs))
