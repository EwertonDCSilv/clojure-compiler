(ns c.keep-distinct)
(defn -main []
  (println (keep (fn [x] (when (odd? x) (* x 10))) [1 2 3]) (keep identity [nil false 1]) (keep identity []))
  (println (distinct [1 2 1 3 2]) (distinct []) (distinct [:a :a nil nil])))
(-main)
