(ns c.clojure-set-superset
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/superset? #{1 2} #{2}) (clojure.set/superset? #{1} #{1 2})))
(-main)
