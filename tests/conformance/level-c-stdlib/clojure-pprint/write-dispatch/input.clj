(ns c.clojure-pprint-write-dispatch
  (:require [clojure.pprint :as pp]))
(defn -main [] (println (pp/write 3 :stream nil :dispatch (fn [x] (print (* x 2))))) (println (pp/write [1] :stream nil :dispatch pp/simple-dispatch)))
(-main)
