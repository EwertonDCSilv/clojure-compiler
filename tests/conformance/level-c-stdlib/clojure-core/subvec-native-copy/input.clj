(ns c.subvec-native-copy)
(defn ioobe [f] (try (f) (catch IndexOutOfBoundsException e [:ioobe (ex-message e)])))
(defn -main []
  (let [v [0 1 2 3 4 5 6 7 8 9]
        big (vec (range 2000))
        s (subvec v 2 8)]
    (println (subvec v 0 0) (subvec v 10) (subvec v 3) (subvec v 2 5) (subvec s 1 3) (subvec (subvec s 1) 2 4))
    (println (count s) (nth s 0) (nth s 5) (get s 9 :none) (peek s) (pop s) (conj s :x) (assoc s 0 :a) (assoc s 6 :end))
    (println (seq s) (reduce + s) (reduce + (subvec v 0 0)) (rseq s) (into [] (map inc) s) (first (subvec v 9)))
    (println (= s [2 3 4 5 6 7]) (= s '(2 3 4 5 6 7)) (= (hash s) (hash [2 3 4 5 6 7])) (vector? s) (meta (subvec (with-meta v {:k 1}) 1 2)))
    (println (subvec v 1.5 3) (subvec v 1 3.9) (subvec v 1N 3) (subvec [] 0) (subvec [:a] 1 1))
    (println (ioobe #(subvec v 5 4)) (ioobe #(subvec v -1)) (ioobe #(subvec v 0 11)) (ioobe #(subvec [] 1)))
    (let [mid (subvec big 5 1990) tail (subvec big 1020 1052) edge (subvec big 31 33)]
      (println (count mid) (nth mid 0) (nth mid 1984) (reduce + mid) (count tail) (first tail) (peek tail) edge)
      (println (= mid (range 5 1990)) (= (hash tail) (hash (vec (range 1020 1052)))) (count (subvec mid 1000)) (nth (subvec mid 1000 1500) 499)))
    (println (loop [w (subvec big 0 200) n 0] (if (< (count w) 2) [n (count w)] (recur (subvec w 1 (dec (count w))) (inc n)))))
    (println (subvec (persistent! (conj! (transient v) 10)) 9))))
(-main)
