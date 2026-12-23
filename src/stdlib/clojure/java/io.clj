;; Compiler-owned native clojure.java.io bridge (issue #232).
;;
;; Required namespaces and qualified references load this module offline.
;; as-file keeps path strings, while file constructs a native File host object.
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

(defn- file-child
  "Returns a native File for a relative child of parent."
  [parent child]
  (let [path (if (instance? java.io.File child) (.getPath child) (as-file child))]
    (when (or (nil? path) (text/starts-with? path "/"))
      (invalid-input :file))
    (java.io.File. parent path)))

(defn file
  "Returns a native File from a path or File. Nil stays nil. Additional
  arguments are relative children, resolved in order without filesystem I/O."
  ([value]
   (if (instance? java.io.File value)
     value
     (when-let [path (as-file value)] (java.io.File. path))))
  ([parent child & children]
   (reduce file-child (file-child (file parent) child) children)))

(defn- reader-options!
  "Accepts the default UTF-8 reader or an explicit UTF-8 encoding option."
  [options]
  (when-not (or (empty? options)
                (and (= 2 (count options))
                     (= :encoding (first options))
                     (string? (second options))
                     (contains? #{"utf-8" "utf8"} (text/lower-case (second options)))))
    (unsupported :reader)))

(defn reader
  "Opens a UTF-8 reader over a File, path or input stream, of class
  java.io.BufferedReader as on the JVM (#1085). Existing readers retain their
  identity. The caller or with-open owns the result. Native
  supports only UTF-8 and performs no JVM URL or classloader coercion."
  [value & options]
  (reader-options! options)
  (cond
    ;; The JVM wraps the InputStreamReader in a BufferedReader (#1085).
    (instance? java.io.InputStream value)
    (__cljn-reader-class! (java.io.InputStreamReader. value "UTF-8") 'java.io.BufferedReader)
    (or (reader? value) (instance? java.io.Reader value)) value
    :else
    (let [path (if (instance? java.io.File value) (.getPath value) (as-file value))]
      (if (and (string? path) (not (text/includes? path "\u0000")))
        (native/reader path)
        (invalid-input :reader)))))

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
