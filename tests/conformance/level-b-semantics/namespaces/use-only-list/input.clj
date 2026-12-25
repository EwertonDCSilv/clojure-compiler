(ns app.main
  (:use [lib.macros :only (twice unless)]))

;; `:only` with a list of names, as algo.monads writes it, refers them like a
;; vector: a syntax-quoted name resolves to the referred Var, so a macro that
;; emits `twice` calls lib.macros/twice (#1269).
(defmacro both [x] `(twice ~x))

(def n (atom 0))
(both (swap! n inc))
(unless false (swap! n inc))
(println `twice `unless `both @n)
