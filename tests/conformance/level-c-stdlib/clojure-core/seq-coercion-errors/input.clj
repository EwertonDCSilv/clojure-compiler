;; Seq coercion of a value that is not seqable throws instead of aborting (#1061).
(defn outcome
  "The class and message of the exception `f` throws, or its result."
  [f]
  (try
    (f)
    (catch IllegalArgumentException e [:iae (.getMessage e)])
    (catch UnsupportedOperationException e [:uoe (.getMessage e)])))

(prn (outcome #(first 1)))
(prn (outcome #(rest 2.5)))
(prn (outcome #(next :k)))
(prn (outcome #(seq 7)))
(prn (outcome #(doall (concat 1 [2]))))
(prn (outcome #(reduce + 1)))
(prn (outcome #(into [] 1)))
(prn (outcome #(apply inc 2.5)))
(prn (outcome #(doall (map inc 3))))
(prn (outcome #(nth 1 0)))
(prn (outcome #(nth :k 0 :nf)))
(prn (outcome #(first nil)))
(prn (outcome #(nth nil 0)))
(prn (outcome #(first [1 2])))

;; apply spreads every seqable last argument through seq.
(prn (apply str "abc"))
(prn (apply list {:a 1}))
(prn (apply + (byte-array [1 2])))
(prn (apply list (conj clojure.lang.PersistentQueue/EMPTY 1 2)))
(prn (apply list (cons 0 (lazy-seq [1 2]))))
(prn (apply list nil))
