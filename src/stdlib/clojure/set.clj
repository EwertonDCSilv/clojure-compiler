;; Compiler-owned native `clojure.set` namespace (issue #231).
;;
;; Embedded like `clojure.string`: `(:require [clojure.set ...])` and qualified
;; `clojure.set/...` references resolve offline to this file. It is pure
;; compiled-core code with the JVM's arities and nil handling.
;;
;; Difference from Clojure/JVM 1.12.5: the native subset has no `disj`, so
;; `intersection` and `difference` rebuild their result with `conj`; a sorted
;; input therefore yields an unsorted set with the same members.
(ns clojure.set)

(defn- bigger-first
  "Returns `[larger smaller]` of two sets by count, `s1` first on ties."
  [s1 s2]
  (if (< (count s1) (count s2)) [s2 s1] [s1 s2]))

(defn union
  "Returns the union of the input sets; with no sets, the empty set.

  Nil inputs act as empty sets, and the union of nils is nil, as on the JVM."
  ([] #{})
  ([s1] s1)
  ([s1 s2]
   (let [[larger smaller] (bigger-first s1 s2)]
     (reduce conj larger smaller)))
  ([s1 s2 & sets] (reduce union (union s1 s2) sets)))

(defn intersection
  "Returns the members present in every input set.

  A nil input makes the result nil, as on the JVM. The result is rebuilt with
  `conj`, so it is unsorted even for sorted inputs."
  ([s1] s1)
  ([s1 s2]
   (let [[larger smaller] (bigger-first s1 s2)]
     (if (nil? smaller)
       nil
       (reduce (fn [acc item] (if (contains? larger item) (conj acc item) acc)) #{} smaller))))
  ([s1 s2 & sets] (reduce intersection (intersection s1 s2) sets)))

(defn difference
  "Returns the members of `s1` absent from every other input set.

  A nil `s1` gives nil, as on the JVM. The result is rebuilt with `conj`, so it
  is unsorted even for a sorted `s1`."
  ([s1] s1)
  ([s1 s2]
   (if (nil? s1)
     nil
     (reduce (fn [acc item] (if (contains? s2 item) acc (conj acc item))) #{} s1)))
  ([s1 s2 & sets] (reduce difference (difference s1 s2) sets)))

(defn subset?
  "Returns true when every member of `s1` is in `s2`."
  [s1 s2]
  (if (<= (count s1) (count s2))
    (every? (fn [item] (contains? s2 item)) s1)
    false))

(defn superset?
  "Returns true when every member of `s2` is in `s1`."
  [s1 s2]
  (subset? s2 s1))

(defn map-invert
  "Returns a map from each value of `m` to its key; a repeated value keeps the last key.

  Eager; nil and empty maps give the empty map."
  [m]
  (reduce-kv (fn [acc k v] (assoc acc v k)) {} m))
