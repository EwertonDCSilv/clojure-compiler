;; Lazy for with :let, :when and :while (ADR-0028 G6).

;; Infinite sources at every level
(prn (take 2 (for [i (range)] i)))
(prn (first (for [i (range) :when (odd? i)] i)))
(prn (nth (for [i (range) :let [b (str i)]] b) 2))
(prn (take 5 (for [i (range) j (range i)] [i j])))
(prn (take 4 (for [i (range) :while (< i 3) j [:a :b]] [i j])))
(prn (take 3 (for [i (range) j (iterate inc 0) :while (< j 1)] [i j])))
(prn (take 4 (for [[k v] (map vector (range) (iterate #(* 2 %) 1)) :when (even? k)] (+ k v))))

;; Modifiers in source order, destructuring and several levels
(prn (for [x [1 2 3 4 5 6] :let [y (* x x)] :when (odd? x) :while (< y 20)] [x y]))
(prn (for [x [1 2 3] y [:a :b] :when (not= [x y] [2 :a])] [x y]))
(prn (for [x (range 4) :while (< x 3) y (range 4) :while (< y x)] [x y]))
(prn (for [{:keys [a b]} [{:a 1 :b 2} {:a 3 :b 4}] [c & more] [[5 6 7]]] [a b c more]))
(prn (for [[k v] {:a 1} x [v (inc v)]] [k x]))
(prn (for [x [1 2] y [] z [3]] [x y z]) (for [x nil] x) (for [x [1 2] :when false] x))
(prn (for [x "ab" y #{1}] [x y]))
(prn (seq? (for [x [1]] x)) (seq? (for [x []] x)))

;; The body runs only on realization
(def log (atom []))
(defn show [x & xs] (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))
(def squares (for [x '(1 2 3 4)] (do (swap! log conj x) (* x x))))
(show @log (first squares) @log (second squares) @log)
(show (doall squares) @log)

;; doseq stays eager
(reset! log [])
(doseq [x [1 2 3] :when (odd? x)] (swap! log conj x))
(prn @log)
