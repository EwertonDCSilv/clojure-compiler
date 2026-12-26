(defn capture [a]
  (let [b (inc a)]
    (fn [a] (fn [] [a b]))))
(prn (((capture 10) 20)))
(prn (loop [a 1 b 2 n 0]
       (if (= n 3) [a b] (recur b a (inc n)))))
