(ns c.clojure-pprint-simple-dispatch
  (:require [clojure.pprint :as pp]))
(defn -main [] (pp/simple-dispatch :k) (println) (println (nil? (pp/simple-dispatch 1))))
(-main)
