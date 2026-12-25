(ns app.main
  (:require [lib.shadow :as s]))

;; A namespace that does not refer lib.shadow's `extend` and `when` keeps the
;; core macros; the library's own code and qualified calls see its macros
;; (#1307).
(defprotocol P (f [x]))

(println (extend String P {:f (fn [x] :core)}) (f "a") (when true :core)
         s/own (s/extend) (s/when))
