;; Compiler-owned native clojure.java.io bridge (issue #232).
;;
;; Required namespaces and qualified references load this module offline. File
;; values are path strings, not Java objects; [:cljn-path string] is also accepted.
;; Existing native writer/output handles keep their identity and ownership.
;; The caller or with-open closes a writer; construction never closes one.
;; Invalid arguments throw :invalid-input. Writer options throw :unsupported; no
;; option is ignored. `resource` searches only the build's embedded resource roots
;; (#409), never a JVM classpath or class loader.
(ns clojure.java.io
  (:require [cljn.io :as native]
            [clojure.string :as text]))

(defn- invalid-input
  "Throws a catchable invalid-input error for `operation`."
  [operation]
  (throw (ex-info "entrada inválida em clojure.java.io"
                  {:kind :invalid-input :operation operation})))

(defn- unsupported
  "Throws an explicit unsupported-operation error for `operation`."
  [operation]
  (throw (ex-info "operação não suportada pelo clojure.java.io nativo"
                  {:kind :unsupported :operation operation})))

(defn- native-path?
  "Returns true for the string-bearing path shape produced by cljn.io/path."
  [value]
  (and (vector? value)
       (= 2 (count value))
       (= :cljn-path (nth value 0))
       (string? (nth value 1))))

(defn as-file
  "Returns a path string for `value`, or nil for nil, without filesystem I/O.

  Accepts one string or native cljn.io/path value; other types throw :invalid-input.
  Unlike JVM java.io.File coercion, the result is a string and keeps spelling
  verbatim: no normalization, URL decoding or Java object support is provided."
  [value]
  (cond
    (nil? value) nil
    (string? value) value
    (native-path? value) (nth value 1)
    :else (invalid-input :as-file)))

(defn writer
  "Returns an existing writer `value` unchanged or eagerly opens its file path.

  New handles truncate and write UTF-8. The caller or with-open owns explicit close;
  no wrapper/extra buffering is introduced for an existing output handle. Accepts
  a string or native path; nil/NUL paths and bad types throw :invalid-input. Unlike
  JVM writer, every trailing option throws :unsupported before opening/truncation.
  Resource, URL, URI, socket and classloader coercions are not implemented."
  [value & options]
  (when-not (empty? options) (unsupported :writer))
  (if (writer? value)
    value
    (let [path (as-file value)]
      (if (and (string? path) (not (text/includes? path "\u0000")))
        (native/writer path)
        (invalid-input :writer)))))

(defn resource
  "Returns the embedded resource named `name`, or nil when it is absent.

  The build embeds the UTF-8 files below each `--resource-path` root, the first
  root winning for a repeated relative name (#409); without roots every name is
  absent, as on the JVM for a resource outside the classpath. The result is a
  `java.net.URL` host object that `slurp` reads; it has no other members. The
  optional loader argument is ignored, as native programs have one fixed resource
  set. A non-string `name` throws :invalid-input. Performs no run-time I/O."
  ([name] (resource name nil))
  ([name _loader]
   (if (string? name)
     (clojure.core/__cljn-resource name)
     (invalid-input :resource))))
