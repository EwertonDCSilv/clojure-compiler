(ns c.clojure-walk-walk
  (:require [clojure.walk :as walk]))
(defn -main []
  (println (walk/walk identity identity [1 2]) (walk/walk inc (fn [x] (reduce + x)) [1 2 3]))
  (println (walk/walk inc identity '(1 2)) (walk/walk inc identity nil)))
(-main)
