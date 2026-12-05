(ns c.pr-str)
(defn -main []
  (println (count (pr-str)) (pr-str 1) (pr-str [1 :a] nil) (pr-str {:k 's}))
  (println (= "[1 2]" (pr-str [1 2])) (= ":a :b" (pr-str :a :b))))
(-main)
