(ns fixture.walk
  (:require [clojure.walk :as walk]))

(defn bump [x] (if (integer? x) (inc x) x))

(println (walk/postwalk bump [1 {:a 2 :b [3 '(4 5)]} 6]))
(println (walk/prewalk bump {:k [1 2] :m {:n 3}}))
(println (walk/postwalk (fn [x] (if (vector? x) (count x) x)) [[1 2] [3 [4 5 6]]]))
(println (walk/walk bump (fn [x] (reduce + x)) [1 2 3]))
(println (walk/walk bump identity '(1 2)))
(println (walk/postwalk-replace {:a :b 1 100} [:a 1 {:a 1}]))
(println (walk/prewalk-replace {[1 2] :pair} [[1 2] [3 4]]))
(println (walk/stringify-keys {:a 1 :b {:c 2} "d" 3}))
(println (walk/postwalk bump nil) (walk/postwalk bump 7) (walk/postwalk bump []))
