(ns c.interpose-transducer-run)

;; `(interpose sep)` is a transducer and `run!` reduces for effects (#1350).
(println (into [] (interpose :sep) [1 2 3]) (sequence (interpose 0) []))
(println (transduce (interpose :s) conj [1 2]) (into [] (comp (interpose :s) (take 2)) [1 2 3]))
(println (conj) (sequence (interpose ", ") ["a" "b"]))
(println (run! (fn [x] (println x)) [1 2]))
(println (run! (fn [x] (if (= x 2) (reduced x) (println :saw x))) [1 2 3]))
