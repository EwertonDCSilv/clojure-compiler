(ns c.clojure-pprint-pprint
  (:require [clojure.pprint :as pp]))
(defn -main [] (pp/pprint [1 {:a 2} '(3 :x)]) (pp/pprint nil) (println (nil? (pp/pprint #{}))))
(-main)
