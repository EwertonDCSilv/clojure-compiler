(ns app.main
  (:require [app.text :as t :refer [shout greeting]]
            [app.nums :refer :all]
            [app.nums :as n]))

(defn twice
  "Not app.text/twice, which only the alias reaches."
  [x]
  (+ x x 1))

(println (shout greeting))
(println (triple 2) (describe 1) (n/triple 3))
(println (twice 5) (t/twice 5))
(prn (t/tagged 7))
(prn ::local (= ::t/kind :app.text/kind))
(require '[app.text :as again])
(println (again/shout "once"))
