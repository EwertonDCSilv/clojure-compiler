;; Builds strings from numbers: str over ranges and clojure.string/join.
(require '[clojure.string :as str])
(println (loop [r 0 acc 0]
           (if (< r 20)
             (recur (inc r) (+ acc (count (str/join "," (map str (range 50000))))))
             acc)))
