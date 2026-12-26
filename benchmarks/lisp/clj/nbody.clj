;; The n-body simulation of the Benchmarks Game, on vectors of maps.
(def solar-mass (* 4.0 Math/PI Math/PI))
(def days-per-year 365.24)
(defn body [x y z vx vy vz m]
  {:x x :y y :z z :vx (* vx days-per-year) :vy (* vy days-per-year) :vz (* vz days-per-year) :m (* m solar-mass)})
(def bodies0
  [(body 0.0 0.0 0.0 0.0 0.0 0.0 1.0)
   (body 4.84143144246472090e+00 -1.16032004402742839e+00 -1.03622044471123109e-01
         1.66007664274403694e-03 7.69901118419740425e-03 -6.90460016972063023e-05 9.54791938424326609e-04)
   (body 8.34336671824457987e+00 4.12479856412430479e+00 -4.03523417114321381e-01
         -2.76742510726862411e-03 4.99852801234917238e-03 2.30417297573763929e-05 2.85885980666130812e-04)
   (body 1.28943695621391310e+01 -1.51111514016986312e+01 -2.23307578892655734e-01
         2.96460137564761618e-03 2.37847173959480950e-03 -2.96589568540237556e-05 4.36624404335156298e-05)
   (body 1.53796971148509165e+01 -2.59193146099879641e+01 1.79258772950371181e-01
         2.68067772490389322e-03 1.62824170038242295e-03 -9.51592254519715870e-05 5.15138902046611451e-05)])
(defn offset-momentum [bs]
  (let [px (reduce + (map #(* (:vx %) (:m %)) bs))
        py (reduce + (map #(* (:vy %) (:m %)) bs))
        pz (reduce + (map #(* (:vz %) (:m %)) bs))]
    (update bs 0 #(assoc % :vx (/ (- px) solar-mass) :vy (/ (- py) solar-mass) :vz (/ (- pz) solar-mass)))))
(defn energy [bs]
  (let [n (count bs)]
    (loop [i 0 e 0.0]
      (if (< i n)
        (let [b (nth bs i)
              e (+ e (* 0.5 (:m b) (+ (* (:vx b) (:vx b)) (* (:vy b) (:vy b)) (* (:vz b) (:vz b)))))
              e (loop [j (inc i) e e]
                  (if (< j n)
                    (let [c (nth bs j) dx (- (:x b) (:x c)) dy (- (:y b) (:y c)) dz (- (:z b) (:z c))]
                      (recur (inc j) (- e (/ (* (:m b) (:m c)) (Math/sqrt (+ (* dx dx) (* dy dy) (* dz dz)))))))
                    e))]
          (recur (inc i) e))
        e))))
(defn advance [bs dt]
  (let [n (count bs)
        bs (loop [i 0 bs bs]
             (if (< i n)
               (recur (inc i)
                      (loop [j (inc i) bs bs]
                        (if (< j n)
                          (let [b (nth bs i) c (nth bs j)
                                dx (- (:x b) (:x c)) dy (- (:y b) (:y c)) dz (- (:z b) (:z c))
                                d2 (+ (* dx dx) (* dy dy) (* dz dz))
                                mag (/ dt (* d2 (Math/sqrt d2)))]
                            (recur (inc j)
                                   (-> bs
                                       (assoc i (assoc b :vx (- (:vx b) (* dx (:m c) mag)) :vy (- (:vy b) (* dy (:m c) mag)) :vz (- (:vz b) (* dz (:m c) mag))))
                                       (assoc j (assoc c :vx (+ (:vx c) (* dx (:m b) mag)) :vy (+ (:vy c) (* dy (:m b) mag)) :vz (+ (:vz c) (* dz (:m b) mag)))))))
                          bs)))
               bs))]
    (mapv (fn [b] (assoc b :x (+ (:x b) (* dt (:vx b))) :y (+ (:y b) (* dt (:vy b))) :z (+ (:z b) (* dt (:vz b))))) bs)))
(let [bs (offset-momentum bodies0)]
  (println (format "%.9f" (energy bs)))
  (println (format "%.9f" (energy (loop [i 0 bs bs] (if (< i 100000) (recur (inc i) (advance bs 0.01)) bs))))))
