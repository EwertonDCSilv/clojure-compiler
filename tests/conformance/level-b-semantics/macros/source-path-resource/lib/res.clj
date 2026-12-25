(ns lib.res
  (:require [clojure.java.io :as io]))

;; As cljfmt's read-resource: a macro reads a file of the classpath while it
;; expands. On the JVM the source directories are on the classpath.
(def read-resource* (comp read-string slurp io/resource))

(defmacro read-resource [path] `'~(read-resource* path))
