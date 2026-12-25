;; Compiler-owned native `clojure.template` namespace (issue #1066).
;;
;; Embedded like `clojure.test`, which uses it for `are`: `(:require
;; [clojure.template ...])` resolves offline to this file. A template is an
;; expression with symbols in place of values; `apply-template` substitutes
;; them and `do-template` repeats the expression for each group of values at
;; macroexpansion time.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - substitution walks lists, seqs, vectors, records (keeping their type,
;;   #1231), maps and sets, keeping their metadata, and replaces symbols only (the JVM's `postwalk-replace` would also
;;   replace a non-symbol form equal to a key, but the keys are symbols);
;; - a map keeps its entries but not its sorted or array type;
;; - `(do-template [] expr values...)` expands to `(do)` instead of not
;;   terminating.
;; An `argv` that is not a vector of symbols fails with the JVM's assertion.
(ns clojure.template)

(defn- substitute
  "Returns `form` with each symbol found in `smap` replaced by its value."
  [smap form]
  (let [walk (fn [sub] (substitute smap sub))
        rebuilt (cond
                  (symbol? form) (if (contains? smap form) (get smap form) form)
                  (seq? form) (apply list (map walk form))
                  (vector? form) (vec (map walk form))
                  (record? form) (reduce (fn [r [k v]] (assoc r (walk k) (walk v))) form form)
                  (map? form) (zipmap (map walk (keys form)) (map walk (vals form)))
                  (set? form) (apply hash-set (map walk form))
                  :else form)]
    (if (and (not (symbol? form)) (meta form))
      (with-meta rebuilt (meta form))
      rebuilt)))

(defn apply-template
  "Returns `expr` with each symbol of the vector `argv` replaced by the value at
  the same position of `values`. Eager; extra values are ignored and a symbol
  without a value is kept. Throws an AssertionError when `argv` is not a vector
  of symbols."
  [argv expr values]
  (assert (vector? argv))
  (assert (every? symbol? argv))
  (substitute (zipmap argv values) expr))

(defn- value-groups
  "Consecutive groups of `size` values; a trailing incomplete group is dropped,
  as `partition` does."
  [size values]
  (if (< (count values) size)
    (list)
    (cons (take size values) (value-groups size (drop size values)))))

(defmacro do-template
  "Expands to a `do` with one copy of `expr` per group of `(count argv)`
  `values`, each through `apply-template`. Extra trailing values that do not
  fill a group are dropped."
  [argv expr & values]
  (let [size (count argv)]
    (if (zero? size)
      `(do)
      `(do ~@(map (fn [group] (apply-template argv expr group))
                  (value-groups size values))))))
