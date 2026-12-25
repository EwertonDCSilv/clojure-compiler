(ns control-flow.case-duplicate-constant-error)

(prn (case 2 (1 2) :a 2 :b :c))
