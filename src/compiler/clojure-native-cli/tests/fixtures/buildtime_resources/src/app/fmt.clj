(ns app.fmt
  (:require [clojure.java.io :as io]))

;; As cljfmt does: a helper reads a classpath resource while a macro expands
;; (#1228).
(def read-resource* (comp read-string slurp io/resource))

(defmacro read-resource [path] `'~(read-resource* path))

(defmacro resource-text [path] (slurp (io/resource path)))

(defmacro resource-found? [path] (some? (io/resource path)))

(def config (read-resource "app/config.edn"))
