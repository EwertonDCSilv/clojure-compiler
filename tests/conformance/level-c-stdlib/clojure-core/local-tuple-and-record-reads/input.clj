;; Vectors and records built and read in the same function (#1176): reads by
;; constant index or field keyword, and the uses that let them escape, keep
;; the JVM results.
(defrecord P [x y])
(defn swap-pair [a b] (let [[x y] [a b]] [y x]))
(defn sum3 [a] (let [v [a (inc a) (* 2 a)]] (+ (nth v 0) (v 1) (get v 2) (count v))))
(defn past-end [a] (let [[x y z] [a a]] [x y z (nth [a] 3 :none)]))
(defn field-sum [a b] (let [p (->P a b) q (P. b a)] (+ (:x p) (:y q) (:y p))))
(defn other-key [a] (let [p (->P a 1)] [(:z p) (:x p) (get p :y)]))
(defn assoc-field [a] (let [p (->P a 1) q (assoc p :x 10)] [(:x p) (:x q) (record? q)]))
(defn kept [a]
  (let [v [a a] p (->P a 2) box (atom nil) f (fn [] (:y p))]
    (reset! box v)
    [@box (f) (count [v v]) (into {} p) (= p (->P a 2)) (map? p)]))
(defn on-one-path [flag a]
  (let [v [a (inc a)]]
    (if flag (vec (reverse v)) (+ (v 0) (v 1)))))
(defn loop-tuples [n]
  (loop [i 0 acc 0]
    (if (< i n)
      (let [[a b] [i (inc i)] p (->P a b)]
        (recur (inc i) (+ acc (:x p) (:y p) (count [a b]))))
      acc)))
(defn thrown [a] (try (throw (ex-info "t" {:v [a a] :p (into {} (->P a a))})) (catch clojure.lang.ExceptionInfo e (ex-data e))))
(defn out-of-range [a] (try (nth [a a] 5) (catch IndexOutOfBoundsException _ :out-of-range)))
(defn returned [a] (let [p (->P a (inc a))] p))

(println (swap-pair 1 2) (sum3 5) (past-end 7))
(println (field-sum 3 4) (other-key 8) (assoc-field 2))
(println (kept 9))
(println (on-one-path true 4) (on-one-path false 4))
(println (loop-tuples 1000))
(println (thrown 6) (out-of-range 1) (into {} (returned 3)) (record? (returned 3)))
