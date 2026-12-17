;; #966: nth past the bounds throws the JVM's catchable exception.
(defn try-nth [c i]
  (try (nth c i) (catch IndexOutOfBoundsException e [(class e) (ex-message e)])))
(doseq [c [[1 2] '(1 2) (map inc [1]) (range 3) "ab" "aéb" (byte-array 2)]]
  (println (try-nth c 5)))
(println (try-nth [1] -1) (try-nth "ab" -1) (try-nth (seq [1 2]) -1))
(println (nth [1 2] 5 :nf) (nth "ab" 1) (nth (map inc [1 2]) 1) (nth nil 3))
(println (try (nth [1] 3) (catch Exception _ :caught-as-exception)))
