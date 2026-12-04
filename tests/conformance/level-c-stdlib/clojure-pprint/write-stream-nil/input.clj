(ns c.clojure-pprint-write-stream-nil
  (:require [clojure.pprint :as pp]))
(defn -main [] (println (pp/write {:a [1 2]} :stream nil :length 5 :level 3)) (println (count (pp/write [] :stream nil))))
(-main)
