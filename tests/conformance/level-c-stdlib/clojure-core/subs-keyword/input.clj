(ns c.subs-keyword)
(defn -main []
  (println (subs "hello" 1) (subs "hello" 1 3) (count (subs "" 0)) (subs "abc" 3))
  (println (keyword "a") (keyword "ns" "a") (keyword nil "b") (keyword 'sym) (keyword :k) (keyword nil))
  (println (= :a (keyword "a")) (= :ns/a (keyword "ns" "a")) (get {:x 1} (keyword "x"))))
(-main)
