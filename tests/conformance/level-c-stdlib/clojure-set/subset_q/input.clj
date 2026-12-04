(ns c.clojure-set-subset
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/subset? #{1} #{1 2}) (clojure.set/subset? #{1 3} #{1 2}) (clojure.set/subset? #{} #{})))
(-main)
