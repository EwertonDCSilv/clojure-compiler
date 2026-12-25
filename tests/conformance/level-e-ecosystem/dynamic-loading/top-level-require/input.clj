(ns e.top-level-require)

;; A top-level require outside the ns form loads its library and records its
;; alias for the forms that follow (#1311).
(require '[clojure.set :as set])

(println (set/union #{1} #{2}) (set/difference #{1 2} #{2}))
