(ns c.clojure-walk-replace-stringify
  (:require [clojure.walk :as walk]))
(defn -main []
  (println (walk/postwalk-replace {:a :b 1 100} [:a 1 {:a 1}]))
  (println (walk/prewalk-replace {[1 2] :pair} [[1 2] [3 4]]))
  (println (walk/stringify-keys {:a 1 :b {:c 2} "d" 3})))
(-main)
