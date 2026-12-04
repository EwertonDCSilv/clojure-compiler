(ns c.clojure-walk-prewalk
  (:require [clojure.walk :as walk]))
(defn -main []
  (println (walk/prewalk identity {:a 1}))
  (println (walk/prewalk (fn [x] (if (integer? x) (inc x) x)) {:k [1 2] :m {:n 3}})))
(-main)
