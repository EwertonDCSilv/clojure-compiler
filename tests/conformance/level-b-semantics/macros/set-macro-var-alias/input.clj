(ns app.main
  (:require [lib.api :as api :refer [unless]]))

;; A Var made a macro with `.setMacro` whose value is the Var of another
;; macro expands through that macro, in its own namespace and from the
;; namespaces that require it, as state-flow.api re-exports its macros
;; (#1308).
(defmacro local-when [test & body]
  `(if ~test (do ~@body) nil))

(def only-when #'local-when)
(.setMacro #'only-when)

(def n (atom 0))
(api/twice (swap! n inc))
(prn @n (only-when true :yes) (only-when false :yes) (unless false :no))
(prn (var? #'local-when))
