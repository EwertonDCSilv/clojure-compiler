(ns c.clojure-set
  (:require [clojure.set :as set]))
(defn -main []
  (println (set/union) (set/union #{1}) (set/union #{1} #{2}) (sort (set/union #{1 2} #{2 3} #{4})) (set/union nil #{1}) (set/union nil nil))
  (println (set/intersection #{1 2}) (set/intersection #{1 2} #{2 3}) (set/intersection #{1 2 3} #{2 3 4} #{3}) (set/intersection #{1} nil) (set/intersection #{1} #{2}))
  (println (set/difference #{1 2}) (set/difference #{1 2 3} #{2}) (set/difference #{1 2 3} #{1} #{3}) (set/difference nil #{1}) (set/difference #{1} #{1}))
  (println (set/subset? #{1} #{1 2}) (set/subset? #{1 3} #{1 2}) (set/subset? #{} #{}) (set/superset? #{1 2} #{2}) (set/superset? #{1} #{1 2}))
  (println (set/map-invert {:a 1 :b 2}) (set/map-invert {}) (set/map-invert nil) (get (set/map-invert {:a 1 :b 1}) 1)))
(-main)
