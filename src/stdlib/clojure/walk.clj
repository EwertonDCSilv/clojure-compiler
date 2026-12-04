;; Compiler-owned native `clojure.walk` namespace (issue #262).
;;
;; Embedded like `clojure.set`: `(:require [clojure.walk ...])` and qualified
;; `clojure.walk/...` references resolve offline to this file. It provides the
;; generic tree traversal used by the pinned Pedestal sources
;; (`io.pedestal.http.route.prefix-tree` calls `postwalk`).
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - maps, vectors, lists and seqs are walked; sets and records are leaves, since
;;   native code has no `set?`/`record?` predicates yet;
;; - a walked map is rebuilt as a new hash map (the JVM keeps sorted maps and
;;   records); map entries reach `inner` as `[k v]` vectors, as JVM map entries do;
;; - walking is eager; `keywordize-keys` waits for a native `keyword` (#229).
;; Errors raised by `inner`/`outer` propagate unchanged.
(ns clojure.walk)

(defn- walk-map
  "Returns a new map of the `[k v]` entries of `form` transformed by `inner`."
  [inner form]
  (reduce-kv (fn [acc k v]
               (let [entry (inner [k v])]
                 (assoc acc (nth entry 0) (nth entry 1))))
             {}
             form))

(defn walk
  "Applies `inner` to each element of `form`, rebuilds a form of the same kind and
  returns `(outer rebuilt)`; any other value is returned as `(outer form)`.

  Eager. Maps (entries as `[k v]` vectors), vectors, lists and seqs are walked;
  sets and records are treated as leaves natively."
  [inner outer form]
  (cond
    (map? form) (outer (walk-map inner form))
    (vector? form) (outer (reduce (fn [acc x] (conj acc (inner x))) [] form))
    (seq? form) (outer (map inner form))
    :else (outer form)))

(defn postwalk
  "Walks `form` depth-first and returns the result of calling `f` on each
  sub-form after its children, bottom-up. Eager; see `walk` for the kinds walked."
  [f form]
  (walk (fn [x] (postwalk f x)) f form))

(defn prewalk
  "Walks `form` and returns the result of calling `f` on each sub-form before its
  children, top-down. Eager; see `walk` for the kinds walked."
  [f form]
  (walk (fn [x] (prewalk f x)) identity (f form)))

(defn- replacer
  "Returns a function mapping a value to its replacement in `smap`, or itself."
  [smap]
  (fn [x] (if (contains? smap x) (get smap x) x)))

(defn postwalk-replace
  "Returns `form` with every sub-form that is a key of `smap` replaced by its value,
  bottom-up."
  [smap form]
  (postwalk (replacer smap) form))

(defn prewalk-replace
  "Returns `form` with every sub-form that is a key of `smap` replaced by its value,
  top-down."
  [smap form]
  (prewalk (replacer smap) form))

(defn- stringify-map
  "Returns map `m` with keyword keys replaced by their names."
  [m]
  (reduce-kv (fn [acc k v] (assoc acc (if (keyword? k) (name k) k) v)) {} m))

(defn stringify-keys
  "Returns `m` with every keyword key, at any depth of nested maps, replaced by its
  name; other keys are unchanged. Eager."
  [m]
  (postwalk (fn [x] (if (map? x) (stringify-map x) x)) m))
