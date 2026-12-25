(ns app.main
  (:require [clojure.core.rrb-vector :as rrb]))

(def big (vec (range 40)))

(println (rrb/catvec) (rrb/catvec [1]) (rrb/catvec [1 2] [3]) (rrb/catvec [1] [] [2 3] [4] [5 6]))
(println (rrb/subvec big 35) (rrb/subvec big 3 6) (rrb/subvec (rrb/catvec [0 1] [2 3 4]) 1 4))
(println (rrb/vector) (rrb/vector 1 2 3) (rrb/vec '(1 2)) (rrb/vec [3 4]) (rrb/vector-of :object 1 :a))
(println (= (rrb/catvec big big) (into big big)) (count (rrb/catvec big big big)) (vector? (rrb/catvec [1] [2])))
(println (conj (rrb/catvec [1] [2]) 3) (peek (rrb/subvec big 0 10)) (pop (rrb/vector 1 2)))
(println (try (rrb/subvec [1 2] 1 5) (catch Exception _ :out-of-bounds)))
