;; The fannkuch-redux benchmark of the Benchmarks Game, on vectors.
(defn flips [p]
  (loop [p p n 0]
    (let [k (nth p 0)]
      (if (zero? k) n
        (recur (into (vec (rseq (subvec p 0 (inc k)))) (subvec p (inc k))) (inc n))))))
(defn fannkuch [n]
  (loop [perm (vec (range n)) counts (vec (range 1 (inc n))) sign 1 checksum 0 maxf 0 permc 0]
    (let [f (flips perm)
          checksum (+ checksum (* sign f))
          maxf (max maxf f)
          ;; next permutation by the counting rotation of the reference program
          [perm counts done]
          (loop [perm perm counts counts r 1]
            (if (= r n) [perm counts true]
              (let [perm (into (conj (subvec perm 1 (inc r)) (nth perm 0)) (subvec perm (inc r)))
                    c (dec (nth counts r))]
                (if (pos? c) [perm (assoc counts r c) false]
                  (recur perm (assoc counts r (inc r)) (inc r))))))]
      (if done [checksum maxf]
        (recur perm counts (- sign) checksum maxf (inc permc))))))
(let [[c m] (fannkuch 9)] (println c) (println m))
