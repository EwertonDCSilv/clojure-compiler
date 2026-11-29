;; Compiler-owned native `clojure.string` namespace (issue #230).
;;
;; Embedded like `clojure.edn`: `(:require [clojure.string ...])` and qualified
;; `clojure.string/...` references resolve offline to this file. It provides the
;; regex-free subset used by the pinned Pedestal sources, built on the internal
;; `__cljn-str-*` primitives of runtime/95_strings.c.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - indices are UTF-8 byte offsets, equal to the JVM's for ASCII text (#216);
;; - case mapping and whitespace cover ASCII only; other text is left unchanged;
;; - `split` and regex arguments of `replace` need the native regex engine and
;;   are not provided; a regex literal is rejected at build time.
;; Non-string arguments fail through the runtime's fatal diagnostic path.
(ns clojure.string
  (:refer-clojure :exclude [replace]))

(defn- as-text
  "Returns `x` as a string when it is a char or string, for match arguments."
  [x]
  (if (string? x) x (str x)))

(defn join
  "Returns the items of `coll` converted with `str` and joined, eagerly.

  With `separator`, it is placed between consecutive items; nil items become
  empty strings, as on the JVM."
  ([coll] (join "" coll))
  ([separator coll]
   (reduce (fn [acc item] (str acc item)) "" (interpose separator coll))))

(defn starts-with?
  "Returns true when string `s` begins with string `substr`."
  [s substr]
  (__cljn-str-starts-with? s substr))

(defn ends-with?
  "Returns true when string `s` ends with string `substr`."
  [s substr]
  (__cljn-str-ends-with? s substr))

(defn index-of
  "Returns the index of `value` (a string or char) in `s` at or after `from`, or nil.

  Indices are UTF-8 byte offsets, equal to the JVM's for ASCII text."
  ([s value] (index-of s value 0))
  ([s value from] (__cljn-str-index-of s (as-text value) from)))

(defn includes?
  "Returns true when string `s` contains string `substr`."
  [s substr]
  (not (nil? (__cljn-str-index-of s substr 0))))

(defn replace
  "Returns `s` with every non-overlapping `match` replaced by `replacement`.

  `match` and `replacement` are both strings or both chars. Regex matches are
  not supported natively."
  [s match replacement]
  (__cljn-str-replace s (as-text match) (as-text replacement)))

(defn upper-case
  "Returns `s` with ASCII letters in upper case; other characters are unchanged."
  [s]
  (__cljn-str-upper s))

(defn lower-case
  "Returns `s` with ASCII letters in lower case; other characters are unchanged."
  [s]
  (__cljn-str-lower s))

(defn trim
  "Returns `s` without leading and trailing ASCII whitespace."
  [s]
  (__cljn-str-trim s 3))

(defn triml
  "Returns `s` without leading ASCII whitespace."
  [s]
  (__cljn-str-trim s 1))

(defn trimr
  "Returns `s` without trailing ASCII whitespace."
  [s]
  (__cljn-str-trim s 2))

(defn blank?
  "Returns true when `s` is nil, empty, or only ASCII whitespace."
  [s]
  (if (nil? s) true (= "" (__cljn-str-trim s 3))))
