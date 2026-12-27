(defn probes [coll]
  (prn (.seq coll true) (.seq coll false))
  (doseq [k [0 2 3 7]]
    (prn (.seqFrom coll k true) (.seqFrom coll k false))))
(probes (sorted-map 2 :b 4 :d 6 :f))
(probes (sorted-set 2 4 6))
(probes (sorted-map-by > 2 :b 4 :d 6 :f))
(probes (sorted-set-by > 2 4 6))
(prn (.seqFrom (sorted-map nil :none 2 :b) nil true))
(prn (.seq (sorted-set) false) (.seqFrom (sorted-map) 2 true))
