(ns c.clojure-core.frequencies)

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(show (frequencies [:a :b :a]))
(show (frequencies []))
(show (frequencies nil))
(show (frequencies [nil nil 1 nil]))
(show (frequencies "abracadabra"))
(show (frequencies '(1 2 1 3 1 2)))
(show (sort (frequencies #{:x :y})))
(show (frequencies {:a 1 :b 1}))
(show (frequencies (map #(mod % 3) (range 10))))
(show (frequencies [[1 2] [1 2] '(1 2) {:k 1} {:k 1}]))
(show (frequencies ["1" 1 1.0 \1]))
(let [counts (frequencies (map #(mod % 97) (range 100000)))]
  (show (count counts) (get counts 0) (get counts 96) (reduce + (vals counts))))
(show (sort (frequencies (range 12))))
