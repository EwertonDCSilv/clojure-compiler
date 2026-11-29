(ns c.cond-thread)
(defn -main [] (println (cond-> 1 true inc false (* 100) (odd? 3) (* 10)) (cond-> [] true (conj :a) nil (conj :b))))
(-main)
