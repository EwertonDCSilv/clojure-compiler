;; A macro body calls, while it expands, the public functions of a namespace
;; its namespace requires: by alias, by :refer and by full name, also through
;; a helper of its own namespace and transitively through that namespace's
;; requires (#923).
(ns main
  (:require [lib.mac :refer [by-alias by-refer by-name scaled via-helper]]
            [lib.support :as support]))

(println (by-alias 1 2 3) (by-refer :x) (by-name 4 5) (scaled 4) (via-helper 7 8))
(println (support/parse [:runtime :too]))
