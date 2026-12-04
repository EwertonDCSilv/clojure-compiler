(ns c.clojure-set-map-invert
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/map-invert {:a 1 :b 2}) (clojure.set/map-invert nil) (get (clojure.set/map-invert {:a 1 :b 1}) 1)))
(-main)
