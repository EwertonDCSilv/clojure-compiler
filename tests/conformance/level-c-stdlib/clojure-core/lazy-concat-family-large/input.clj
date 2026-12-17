;; Lazy concat, interleave, interpose, partition, partition-by, distinct,
;; flatten and drop-last over a million items, or 200 000 for the
;; costlier per-item apply concat and flatten (ADR-0028 G5).

(def big (range 1000000))
(def medium (range 200000))
(prn (count (concat big big)))
(prn (count (apply concat (map vector medium))))
(prn (count (interleave big big)))
(prn (count (interpose 0 big)))
(prn (count (partition 2 big)))
(prn (count (partition-by #(quot % 10) big)))
(prn (count (distinct (map #(mod % 1000) big))))
(prn (count (flatten (map vector medium medium))))
(prn (count (drop-last 10 big)))
