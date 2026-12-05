(ns c.subvec)
(defn -main []
  (println (subvec [1 2 3 4 5] 2) (subvec [1 2 3 4 5] 1 3) (subvec [1 2 3] 3) (subvec [1 2 3] 1 1))
  (println (count (subvec [:a :b :c] 1)) (conj (subvec [1 2 3] 0 2) 9))
  (println (try (subvec [1 2 3] 2 5) (catch Exception _ :out-of-bounds))
           (try (subvec [1 2 3] 2 1) (catch Exception _ :out-of-bounds))))
(-main)
