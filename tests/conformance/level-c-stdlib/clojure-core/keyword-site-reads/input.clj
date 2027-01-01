(ns c.keyword-site-reads)
;; One (:k m) or (get m :k) site meets records of several layouts, an
;; extension key, maps, nil, a record without fields and a record whose
;; 33 keys leave the tail of their vector (#1168).
(defrecord P [x y])
(defrecord Q [y x])
(defrecord R [a b])
(defrecord Empty [])
(defrecord Wide [f0 f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 f13 f14 f15 f16 f17 f18 f19 f20 f21 f22 f23 f24 f25 f26 f27 f28 f29 f30 f31 f32])
(defn px [r] (:x r))
(defn gy [r] (get r :y))
(defn wide-ends [w] [(:f0 w) (:f32 w) (get w :f16)])
(defn -main []
  (println (px (->P 1 2)) (px (->Q 3 4)) (px (->P 5 6)) (px {:x 7}) (px nil) (px (->R 8 9))
           (px (assoc (->R 1 2) :x 10)) (px (map->P {:x 11 :y 12 :z 13})) (px (assoc (->P 1 2) :x 14))
           (px (dissoc (->P 1 2) :y)) (px {:y 1}) (px {}) (px (->P 16 0)) (px (hash-map :x 17)) (px (->Empty)) (px (assoc (->Empty) :x 15)) (px "x") (px 42))
  (println (gy (->Q 1 2)) (gy (->P 1 2)) (gy (with-meta (->P 3 4) {:m 1})) (gy (->R 1 2)) (gy (sorted-map :y 5)))
  (println (wide-ends (->Wide 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32)) (wide-ends (->P 1 2)) (wide-ends (assoc (->P 1 2) :f32 :e)))
  (println (loop [i 0 acc 0 r (->P 1 2)]
             (if (< i 100)
               (recur (inc i) (+ acc (:x r) (get r :y)) (if (even? i) (->Q i 1) (->P 1 i)))
               acc))))
(-main)
