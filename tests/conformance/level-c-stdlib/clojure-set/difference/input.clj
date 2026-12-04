(ns c.clojure-set-difference
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/difference #{1 2} #{2}) (clojure.set/difference #{1 2 3} #{1} #{3}) (clojure.set/difference nil #{1})))
(-main)
