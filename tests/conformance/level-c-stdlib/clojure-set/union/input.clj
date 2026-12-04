(ns c.clojure-set-union
  (:require [clojure.set]))
(defn -main [] (println (clojure.set/union) (clojure.set/union #{1} #{2}) (clojure.set/union nil #{1}) (clojure.set/union nil nil)))
(-main)
