(ns b.refer-main
  (:require [lib.util :as u :refer [shout greeting]]
            [lib.more :refer :all])
  (:use [lib.extra :only [quad]]))

(defn twice
  "Shadows nothing referred: lib.util/twice is not referred here."
  [x]
  (+ x x 1))

(println (shout greeting))
(println (map shout ["a" "b"]))
(println (triple 2) (describe 1) (quad 3))
(println (twice 5) (u/twice 5))
