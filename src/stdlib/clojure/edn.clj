;; Compiler-owned native `clojure.edn` namespace.
;;
;; Always-available sugar like `cljn.io`: a qualified reference to
;; `clojure.edn/read-string` auto-loads this module. The native subset reads the
;; EDN grammar of `clojure.core/read-string` without its reader macros and regex
;; literals (#988) and without reader eval, plus tagged literals through the
;; `:readers` and `:default` options (#752); malformed or unsupported input
;; throws `{:kind :invalid-input}`.
(ns clojure.edn)

(defn- fail
  "Throws the stable invalid-input payload used by this native subset."
  []
  (throw {:kind :invalid-input}))

(defn- tag-reader
  "Returns the tag callback the runtime reader calls with each tag symbol and
  the value read after it, innermost tag first, as clojure.lang.EdnReader
  does: the `:readers` function of the tag, else the built-in `inst` and `uuid`
  readers, else the `:default` function of the tag and value, else a
  RuntimeException `No reader function for tag <tag>`. The runtime reader has
  no built-in `inst` or `uuid` reader, so those tags without a `:readers` entry
  throw `{:kind :invalid-input}`, where the JVM reads a Date or UUID."
  [options]
  (let [readers (:readers options)
        default (:default options)]
    (fn [tag value]
      (let [handler (get readers tag)]
        (cond
          handler (handler value)
          (contains? '#{inst uuid} tag) (fail)
          default (default tag value)
          :else (throw (RuntimeException. (str "No reader function for tag " tag))))))))

#_{:clj-kondo/ignore [:unresolved-symbol :type-mismatch]}
(defn read-string
  "Reads one EDN value from a string. The optional leading options map supplies
  `:readers`, a map from tag symbol to a function of the value, and `:default`,
  a function of the tag and value for other tags; each runs while the value is
  read. `:eof` is ignored. An unknown tag throws RuntimeException; malformed or
  unsupported input raises `:invalid-input`."
  ([s] (if (string? s) (__cljn-read-string-tagged s (tag-reader {})) (fail)))
  ([options s] (if (string? s) (__cljn-read-string-tagged s (tag-reader options)) (fail))))

#_{:clj-kondo/ignore [:unresolved-symbol :type-mismatch]}
(defn read
  "Reads one EDN value from a string reader, applying `:readers` and `:default`
  as `read-string` does. With an options map, an exhausted reader yields the
  map's `:eof` value; without one it raises `:invalid-input`."
  ([reader] (if (reader-eof? reader) (fail) (__cljn-read-from-tagged reader (tag-reader {}))))
  ([options reader]
   (if (reader-eof? reader)
     (:eof options)
     (__cljn-read-from-tagged reader (tag-reader options)))))
