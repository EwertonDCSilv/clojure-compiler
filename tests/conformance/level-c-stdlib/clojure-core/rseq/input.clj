(prn (rseq []) (rseq (sorted-map)) (rseq (sorted-set)))
(prn (rseq [:a nil :c]))
(prn (rseq (sorted-set 2 1 3 2)))
(let [pending (sorted-map -1 :rest 3 :third 1 :first)]
  (prn (rseq pending))
  (prn (key (first (rseq pending))) (val (first (rseq pending)))))
