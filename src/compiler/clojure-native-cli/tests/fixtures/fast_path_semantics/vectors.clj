(ns fast-path.vectors)
(defn trace [log x] (swap! log conj x) x)
(defn triple [a b c] [a b c])
(defn thirty-two [x]
  [x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x (inc x)])
(defn thirty-three [x]
  [x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x x (inc x)])
(defn euclid [a b]
  (if (zero? b) [a 1 0]
      (let [[g x y] (euclid b (mod a b))] [g y (- x (* (quot a b) y))])))
(defn -main []
  (let [log (atom [])
        v [(trace log :a) (trace log "b") (trace log 3)]]
    (println v @log (count v) (vector? v)))
  (let [x 7 one [x] t (triple x "s" nil)]
    (println one t (conj t :d) t (assoc t 0 :z) t (= t [7 "s" nil]) (= t '(7 "s" nil))))
  (let [v (thirty-two 1)]
    (println (count v) (nth v 0) (peek v) (count (conj v 9)) (peek (conj v 9)) (pop (conj v 9)))
    (println (= v (conj (vec (repeat 31 1)) 2)) (contains? #{v} (vec v)) (get {v :hit} (conj (vec (repeat 31 1)) 2))))
  (let [v (thirty-three 1)] (println (count v) (peek v) (subvec v 30)))
  (println (try [1 (throw (ex-info "boom" {})) 3] (catch Exception e (ex-message e))))
  (println [[1 [2]] [(str "x" 1) {:k [3]}]] (euclid 240 46) (euclid 17 5)))
(-main)
