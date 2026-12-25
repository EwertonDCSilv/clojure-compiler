;; Compiler-owned native `clojure.walk` namespace (issue #262).
;;
;; Embedded like `clojure.set`: `(:require [clojure.walk ...])` and qualified
;; `clojure.walk/...` references resolve offline to this file. It provides the
;; generic tree traversal used by the pinned Pedestal sources
;; (`io.pedestal.http.route.prefix-tree` calls `postwalk`).
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - records, maps, vectors, lists and seqs are walked; sets are leaves;
;; - a walked record keeps its type, as on the JVM; a walked map is rebuilt as a new
;;   hash map (the JVM keeps sorted maps); map and record entries reach `inner` as
;;   `[k v]` vectors, as JVM map entries do;
;; - walking is eager.
;; Errors raised by `inner`/`outer` propagate unchanged.
(ns clojure.walk)

(defn- walk-entries
  "Returns `init` with the `[k v]` entries of `form`, transformed by `inner`,
  associated in turn."
  [inner init form]
  (reduce-kv (fn [acc k v]
               (let [entry (inner [k v])]
                 (assoc acc (nth entry 0) (nth entry 1))))
             init
             form))

(defn walk
  "Applies `inner` to each element of `form`, rebuilds a form of the same kind and
  returns `(outer rebuilt)`; any other value is returned as `(outer form)`.

  Eager, as on the JVM: `inner` runs on every element before `outer`, also for
  lists and lazy seqs. Records (associating the transformed entries onto the
  record, as on the JVM), maps (entries as `[k v]` vectors), vectors, lists
  (rebuilt as lists) and other seqs (realized with `doall`) are walked; sets are
  treated as leaves natively."
  [inner outer form]
  (cond
    (record? form) (outer (walk-entries inner form form))
    (map? form) (outer (walk-entries inner {} form))
    (vector? form) (outer (reduce (fn [acc x] (conj acc (inner x))) [] form))
    (list? form) (outer (apply list (map inner form)))
    (seq? form) (outer (doall (map inner form)))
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

(defn- keywordize-map
  "Returns map `m` with string keys replaced by keywords of that name."
  [m]
  (reduce-kv (fn [acc k v] (assoc acc (if (string? k) (keyword k) k) v)) {} m))

(defn keywordize-keys
  "Returns `m` with every string key, at any depth of nested maps, replaced by the
  keyword of that name; other keys are unchanged (#1271). Eager."
  [m]
  (postwalk (fn [x] (if (map? x) (keywordize-map x) x)) m))

(defn stringify-keys
  "Returns `m` with every keyword key, at any depth of nested maps, replaced by its
  name; other keys are unchanged. Eager."
  [m]
  (postwalk (fn [x] (if (map? x) (stringify-map x) x)) m))
