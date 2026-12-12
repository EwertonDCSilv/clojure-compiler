(ns official-reader.numbers)

(doseq [x [2147483647 +1 1 +0 0 -0 -1 -2147483648
           2147483648 -2147483649]]
  (println x (instance? Long x)))

(let [x 0.0]
  (let [sequence (loop [i 0 l '()]
                   (if (< i 5)
                     (recur (inc i) (conj l i))
                     l))]
    (println (= [4 3 2 1 0] sequence))
    (println (every? #(instance? Long %) sequence))))
