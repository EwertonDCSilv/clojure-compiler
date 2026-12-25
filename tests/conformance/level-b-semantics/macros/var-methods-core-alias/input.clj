;; record?, Var methods and core macros through a clojure.core alias, in a
;; macro body (bootstrap interpreter) and in compiled code (#1266).
(ns app (:require [clojure.core :as core]))

(def v 1)
(def unset)
(declare unbound-v)

(defmacro probe []
  (list 'quote
        [(record? {:a 1}) (record? nil)
         (.isBound #'v) (.isBound #'unbound-v)
         (.hasRoot #'v) (.hasRoot #'unbound-v) (.getRawRoot #'v)
         (core/for [x [1 2]] (* 10 x)) (core/when true :w) (core/-> 1 inc)]))

(println (probe))
(println [(record? {:a 1}) (.isBound #'v) (.isBound #'unset)
          (.hasRoot #'v) (.hasRoot #'unset) (.getRawRoot #'v)
          (core/for [x [1 2]] (* 10 x)) (core/when true :w) (core/-> 1 inc)])
