(ns c.clojure-set-intersection
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/intersection #{1 2} #{2 3}) (clojure.set/intersection #{1 2 3} #{2 3 4} #{3}) (clojure.set/intersection #{1} nil)))
(-main)
