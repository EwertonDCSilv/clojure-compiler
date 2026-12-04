(ns c.clojure-walk-postwalk
  (:require [clojure.walk :as walk]))
(defn -main []
  (println (walk/postwalk identity {:a 1}))
  (println (walk/postwalk (fn [x] (if (integer? x) (inc x) x)) [1 {:a 2 :b [3 '(4 5)]} 6]))
  (println (walk/postwalk (fn [x] (if (vector? x) (count x) x)) [[1 2] [3 [4 5 6]]]))
  (println (walk/postwalk identity nil) (walk/postwalk identity []) (walk/postwalk inc 7)))
(-main)
