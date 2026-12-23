;; Compiler-owned native `clojure.data` namespace (issue #1218).
;;
;; Embedded like `clojure.walk`: `(:require [clojure.data :as data])` resolves
;; offline to this file. zprint, expound, kaocha and expectations compare
;; values with `diff`.
;;
;; `diff` sorts each value into an equality partition: `:set` for sets, `:map`
;; for maps and records, `:sequential` for vectors, lists, seqs and arrays, and
;; `:atom` for everything else (strings, numbers, nil, keywords...). Values in
;; different partitions are entirely different. Maps are compared key by key,
;; sequentials index by index, and sets by membership; equal parts are kept,
;; recursively, in the third result.
;;
;; Difference from Clojure/JVM 1.12.5: the JVM dispatches through the
;; `EqualityPartition` and `Diff` protocols, which user code can extend; here
;; the partition is fixed, so a new type cannot change how it is compared.
(ns clojure.data
  (:require [clojure.set :as set]))

(declare diff)

(defn- equality-partition
  "The partition of `x`: `:set`, `:map`, `:sequential` or `:atom`."
  [x]
  (cond
    (nil? x) :atom
    (set? x) :set
    ;; `map?` is false for records here (#1231), so they are named explicitly.
    (or (map? x) (record? x)) :map
    (sequential? x) :sequential
    :else :atom))

(defn- atom-diff
  "The diff of two values compared as wholes."
  [a b]
  (if (= a b) [nil nil a] [a b nil]))

(defn- diff-associative-key
  "The three-part diff of key `k` of the associative values `a` and `b`, each
  part a one-entry map or nil."
  [a b k]
  (let [va (get a k)
        vb (get b k)
        [only-a only-b both] (diff va vb)
        in-a (contains? a k)
        in-b (contains? b k)
        same (and in-a in-b (or (some? both) (and (nil? va) (nil? vb))))]
    [(when (and in-a (or (some? only-a) (not same))) {k only-a})
     (when (and in-b (or (some? only-b) (not same))) {k only-b})
     (when same {k both})]))

(defn- diff-associative
  "The three-part diff of associative `a` and `b` over the keys `ks`, as maps."
  [a b ks]
  (reduce (fn [acc key-diff] (doall (map merge acc key-diff)))
          [nil nil nil]
          (map (fn [k] (diff-associative-key a b k)) ks)))

(defn- vectorize
  "The vector with the values of the index-keyed map `m`, nil in the gaps, or
  nil for an empty map."
  [m]
  (when (seq m)
    (reduce (fn [result [k v]] (assoc result k v))
            (vec (repeat (apply max (keys m)) nil))
            m)))

(defn- sequential-diff
  "The diff of two sequentials, compared index by index, as vectors."
  [a b]
  (vec (map vectorize
            (diff-associative (vec a) (vec b) (range (max (count a) (count b)))))))

(defn- set-diff
  "The diff of two sets: the members only in `a`, only in `b`, and in both."
  [a b]
  [(not-empty (set/difference a b))
   (not-empty (set/difference b a))
   (not-empty (set/intersection a b))])

(defn diff
  "Recursively compares `a` and `b` and returns `[things-only-in-a
  things-only-in-b things-in-both]`. Maps and records compare key by key (the
  result is a seq of maps), sequentials index by index (vectors with nil
  gaps) and sets by membership; values of different kinds are wholly
  different, and equal values give `[nil nil a]`. Eager."
  [a b]
  (if (= a b)
    [nil nil a]
    (let [kind (equality-partition a)]
      (if (= kind (equality-partition b))
        (case kind
          :set (set-diff a b)
          :map (diff-associative a b (set/union (keys a) (keys b)))
          :sequential (sequential-diff a b)
          (atom-diff a b))
        (atom-diff a b)))))
