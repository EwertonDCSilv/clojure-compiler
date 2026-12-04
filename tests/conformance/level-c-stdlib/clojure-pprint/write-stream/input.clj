(ns c.clojure-pprint-write-stream
  (:require [clojure.pprint :as pp]))
(defn -main [] (println (nil? (pp/write [9] :stream *out*))) (println (nil? (pp/write :d))))
(-main)
