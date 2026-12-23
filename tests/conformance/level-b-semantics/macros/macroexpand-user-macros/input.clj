;; A macro body expands user macros with macroexpand-1 and macroexpand, as
;; core.match, meander and specter inspect other macros' expansions (#1114):
;; a macro of the same namespace, one of a required namespace by alias and
;; one referred from it. macroexpand stops at the first non-macro head.
(ns main
  (:require [app.macros :as m :refer [twice-twice]]))

(defmacro inc-of [x] `(inc ~x))

(defmacro chain [x] `(inc-of ~x))

(defmacro show [form] (pr-str (macroexpand-1 form) (macroexpand form)))

(println (show (inc-of 1)))
(println (show (chain 2)))
(println (show (m/twice 3)))
(println (show (twice-twice 4)))
(println (show (+ 1 2)))
