;; A macro body calls the functions of a library whose namespace starts with
;; `clojure.` but which the compiler does not embed, as clojure.tools.macro
;; for algo.monads: by alias, by :refer and by full name (#1124). A macro
;; namespace that :uses a prefix list before the helper library, as
;; potemkin.types does, still reaches the helper's functions.
(ns main
  (:require [clojure.parity.helpers :as h :refer [twice]]
            [clojure.parity.macros :refer [used]]))

(defmacro by-alias [x] (h/twice x))

(defmacro by-refer [x] (twice x))

(defmacro by-name [x] (clojure.parity.helpers/tagged x))

(println (by-alias 2) (by-refer 3) (by-name :k) (used 5))
