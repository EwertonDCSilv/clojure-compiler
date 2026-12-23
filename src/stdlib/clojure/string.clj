;; Compiler-owned native `clojure.string` namespace (issue #230).
;;
;; Embedded like `clojure.edn`: `(:require [clojure.string ...])` and qualified
;; `clojure.string/...` references resolve offline to this file. It provides the
;; subset used by the pinned Pedestal sources, built on the internal
;; `__cljn-str-*` primitives of runtime/95_strings.c and, for regex arguments,
;; on the compiled core's Pattern engine (ADR-0022, #372).
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - none for indices: they count UTF-16 units, as on the JVM (#216, #322);
;; - case mapping and whitespace cover ASCII only; other text is left unchanged;
;; - regex arguments follow the ADR-0022 dialect of java.util.regex; patterns
;;   outside it are rejected at build time (literals) or throw
;;   PatternSyntaxException (`re-pattern`);
;; - `capitalize` maps ASCII letters only (#229).
;; Non-string arguments fail through the runtime's fatal diagnostic path.
(ns clojure.string
  (:refer-clojure :exclude [replace]))

(defn- pattern?
  "Returns true when `x` is a java.util.regex.Pattern."
  [x]
  (instance? java.util.regex.Pattern x))

(defn- as-text
  "Returns `x` as a string when it is a char or string, for match arguments."
  [x]
  (if (string? x) x (str x)))

(defn join
  "Returns the items of `coll` converted with `str` and joined, eagerly.

  With `separator`, converted with `str` too, it is placed between consecutive
  items; nil items become empty strings, as on the JVM. The text accumulates in
  one native StringBuilder, so the cost is linear in the result length (#405)."
  ([coll] (join "" coll))
  ([separator coll]
   (let [sep (str separator)
         sb (__cljn-sb-new 16)]
     (loop [items (seq coll)
            first? true]
       (if items
         (do
           (when-not first?
             (__cljn-sb-append sb sep))
           (__cljn-sb-append sb (str (first items)))
           (recur (next items) false))
         (__cljn-sb-to-string sb))))))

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

  Indices count UTF-16 units, as on the JVM (#322)."
  ([s value] (index-of s value 0))
  ([s value from] (__cljn-str-index-of s (as-text value) from)))

(defn includes?
  "Returns true when string `s` contains string `substr`."
  [s substr]
  (not (nil? (__cljn-str-index-of s substr 0))))

(defn replace
  "Returns `s` with every non-overlapping `match` replaced by `replacement`.

  `match` and `replacement` are both strings or both chars, or `match` is a
  Pattern and `replacement` a string, where `$n` names group n and a backslash
  quotes the next character as in Java, or a function of the match's groups
  (shaped as `re-find` returns them) whose string result is taken literally.
  Eager."
  [s match replacement]
  (if (pattern? match)
    (__cljn-regex-replace s match replacement false)
    (__cljn-str-replace s (as-text match) (as-text replacement))))

(defn replace-first
  "Returns `s` with the first `match` replaced by `replacement`, with the
  argument forms of `replace`: strings or chars literally, or a Pattern with a
  Java replacement string or a function of the match's groups."
  [s match replacement]
  (if (pattern? match)
    (__cljn-regex-replace s match replacement true)
    (let [text (as-text match)
          at (index-of s text)]
      (if at
        (str (subs s 0 at) (as-text replacement) (subs s (+ at (count text))))
        s))))

(defn split
  "Splits string `s` around the matches of Pattern `re` into a vector, as
  java.util.regex.Pattern.split: with `limit` positive at most `limit` parts
  (the last holds the rest), negative all parts, and 0 (the default) all parts
  without trailing empty strings. A zero-width match at the start makes no
  leading empty part; without any match the result is `[s]`."
  ([s re] (split s re 0))
  ([s re limit] (__cljn-regex-split s re limit)))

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

(defn trim-newline
  "Returns `s` without its trailing newline and carriage-return characters
  (#1229); other trailing whitespace is kept."
  [s]
  (loop [end (count s)]
    (if (and (pos? end) (contains? #{\newline \return} (nth s (dec end))))
      (recur (dec end))
      (subs s 0 end))))

(defn blank?
  "Returns true when `s` is nil, empty, or only ASCII whitespace."
  [s]
  (if (nil? s) true (= "" (__cljn-str-trim s 3))))

(defn last-index-of
  "Returns the index of the last `value` (a string or char) in `s` at or before
  `from` (default the end of `s`), or nil.

  Indices count UTF-16 units, as on the JVM (#322). O(n*m)."
  ([s value] (last-index-of s value (count s)))
  ([s value from]
   (let [needle (as-text value)]
     (loop [i 0 found nil]
       ;; `index-of` clamps a start past the end to the end, so stop once the
       ;; match no longer advances (an empty needle matches at every index).
       (let [at (__cljn-str-index-of s needle i)]
         (if (and at (>= at i) (<= at from))
           (recur (inc at) at)
           found))))))

(defn- strip-cr
  "Returns `line` without one trailing carriage return."
  [line]
  (if (ends-with? line "\r") (subs line 0 (dec (count line))) line))

(defn- drop-trailing-empty
  "Returns vector `lines` without its trailing empty strings, as Java's split does."
  [lines]
  (loop [n (count lines)]
    (if (and (pos? n) (= "" (nth lines (dec n))))
      (recur (dec n))
      (subvec lines 0 n))))

(defn escape
  "Returns `s` with each character `c` for which `(cmap c)` is truthy replaced
  by `(str (cmap c))`; other characters are kept. `cmap` is usually a map
  from characters to strings, but any function works (#1128). Eager."
  [s cmap]
  (apply str (map (fn [c] (if-let [replacement (cmap c)] (str replacement) c)) s)))

(defn split-lines
  "Returns a vector of the lines of `s`, split on `\\n` or `\\r\\n`.

  Trailing empty lines are dropped and an empty `s` gives `[\"\"]`, as on the JVM.
  Eager; needs no regex."
  [s]
  (if (= "" s)
    [""]
    (loop [start 0 lines []]
      (let [at (__cljn-str-index-of s "\n" start)]
        (if (nil? at)
          (drop-trailing-empty (conj lines (subs s start)))
          (recur (inc at) (conj lines (strip-cr (subs s start at)))))))))

(defn capitalize
  "Returns `s` with its first character in upper case and the rest in lower case.

  Only ASCII letters change (#229)."
  [s]
  (__cljn-str-capitalize s))
