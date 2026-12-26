;; Deterministic random histories use a small modulus to avoid overflow.
(defn advance [seed]
  (mod (+ (* 25173 seed) 13849) 65536))

(defn step [v seed]
  (let [i (mod seed (count v))]
    (case (mod seed 3)
      0 (conj v seed)
      1 (assoc v i seed)
      2 (pop v))))

(defn key-for [seed]
  (case (mod seed 11)
    0 "Aa"
    1 "BB"
    (str (mod seed 37))))

(defn change [coll seed]
  (let [k (key-for seed)
        insert? (odd? (quot seed 64))]
    (if (map? coll)
      (if insert? (assoc coll k seed) (dissoc coll k))
      (if insert? (conj coll k) (disj coll k)))))

(defn snapshots [initial update seed]
  (loop [value initial
         seed seed
         remaining 64
         versions []]
    (if (zero? remaining)
      versions
      (let [snapshot (pr-str value)
            probe (if (vector? value) 0 (key-for seed))
            lookup (get value probe)
            saved (fn [] [(pr-str value) (get value probe)])]
        (recur (update value seed)
               (advance seed)
               (dec remaining)
               (conj versions [saved [snapshot lookup]]))))))

(defn history-valid? [initial update seed]
  (every? (fn [[saved expected]] (= expected (saved)))
          (snapshots initial update seed)))

(def root (vec (range 64)))

(defn transient-history-valid? [seed]
  (let [source @#'root
        snapshot (pr-str source)
        index (mod seed (count source))
        first-branch (transient source)
        second-branch (transient source)
        key (key-for seed)
        basemap (zipmap (map str (range 40)) (range 40))
        basetest (set (keys basemap))]
    (alter-var-root #'root #(conj % seed))
    (and (= [snapshot seed] [(pr-str source) (peek @#'root)])
         (= (assoc source index seed)
            (persistent! (assoc! first-branch index seed)))
         (= (conj source seed)
            (persistent! (conj! second-branch seed)))
         (= (assoc basemap key seed)
            (persistent! (assoc! (transient basemap) key seed)))
         (= (conj basetest key)
            (persistent! (conj! (transient basetest) key))))))

(prn (= (hash "Aa") (hash "BB")))
(doseq [seed [1741 47017 65521]]
  (prn (history-valid? (vec (range 64)) step seed)
       (history-valid? {"Aa" 1 "BB" 2} change seed)
       (history-valid? #{"Aa" "BB"} change seed)
       (history-valid? (sorted-map "Aa" 1 "BB" 2) change seed)
       (history-valid? (sorted-set "Aa" "BB") change seed)
       (transient-history-valid? seed)))
