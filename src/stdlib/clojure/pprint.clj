;; Compiler-owned native `clojure.pprint` namespace (issue #243).
;;
;; Embedded like `clojure.string`: `(:require [clojure.pprint ...])` and qualified
;; `clojure.pprint/...` references resolve offline to this file. It provides the
;; subset used by the pinned Pedestal sources — `pprint`, `simple-dispatch` and
;; `write` — on top of the native `pr` and the `*out*` rebinding of `binding` and
;; `with-out-str`.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - output is the single-line `pr` form; there is no pretty layout, so data the
;;   JVM would break across lines at the right margin stays on one line;
;; - a `:dispatch` function applies to the top-level object only; nested elements
;;   print with `pr` instead of being dispatched again;
;; - `:length`, `:level` and the other `write` options are accepted and ignored;
;; - strings print unquoted, like the native `pr` (ADR-0016).
;; Errors come from the dispatch function or the writer and propagate unchanged.
(ns clojure.pprint)

(defn simple-dispatch
  "Prints `object` to `*out*` with `pr` on one line and returns nil.

  Accepts any value. Unlike the JVM, it needs no pretty-writer context, and
  collections are not laid out across lines."
  [object]
  (pr object))

(defn- write-options
  "Returns the keyword options of `write` as a map, from alternating `pairs`."
  [pairs]
  ;; loop instead of `(apply hash-map pairs)`: variadic primitives are not
  ;; values natively (#233).
  (loop [opts {} remaining pairs]
    (if (seq remaining)
      (recur (assoc opts (first remaining) (second remaining))
             (rest (rest remaining)))
      opts)))

(defn- print-with
  "Calls `dispatch` on `object` with `*out*` bound to `stream`, or to the current
  `*out*` when `stream` is true. Returns nil."
  [dispatch object stream]
  (if (= true stream)
    (dispatch object)
    (binding [*out* stream] (dispatch object)))
  nil)

(defn write
  "Prints `object` with the `:dispatch` function (default `simple-dispatch`).

  Options are alternating keywords and values. With `:stream nil` it returns the
  printed text as a string; with `:stream` a writer it prints there, and by
  default (or `:stream true`) to `*out*`, returning nil. Eager. `:length`,
  `:level` and other options are ignored; the dispatch function is applied to
  the top-level object only and output stays on one line, unlike the JVM."
  [object & options]
  (let [opts (write-options options)
        dispatch (get opts :dispatch simple-dispatch)
        stream (get opts :stream true)]
    (if (nil? stream)
      (with-out-str (dispatch object))
      (print-with dispatch object stream))))

(defn pprint
  "Prints `object` with `simple-dispatch` followed by a newline and returns nil.

  The optional `writer` receives the output instead of `*out*`. Output is the
  single-line `pr` form; the JVM pretty layout across lines is not provided."
  ([object]
   (simple-dispatch object)
   (newline))
  ([object writer]
   (binding [*out* writer] (pprint object))))
