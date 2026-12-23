;; clojure.data/diff over atoms, sets, maps, sequentials and nesting (#1218).
(ns user
  (:require [clojure.data :as data]))

(prn (data/diff 1 1) (data/diff 1 2) (data/diff "a" "b") (data/diff nil 1))
(prn (data/diff #{1 2 3} #{2 3 4}) (data/diff #{1} #{1}) (data/diff #{1} #{2}))
(prn (data/diff {:a 1 :b 2} {:a 1 :b 3 :c 4}))
(prn (data/diff {:a {:x 1 :y 2}} {:a {:x 1 :y 3}}))
(prn (data/diff {:a nil} {:a nil :b nil}) (data/diff {:a nil} {}))
(prn (data/diff [1 2 3] [1 5 3 4]) (data/diff [1 2] '(1 2)) (data/diff [[1 2] 3] [[1 4] 3]))
(prn (data/diff [1 2 3] [1]) (data/diff [] [1]))
(prn (data/diff [1 2] #{1 2}) (data/diff {:a 1} [1]) (data/diff :k {:k 1}))
(defrecord P [x y])
(prn (data/diff (->P 1 2) (->P 1 3)))
(prn (data/diff {:k [1 {:z #{1 2}}]} {:k [1 {:z #{2 3}}]}))
