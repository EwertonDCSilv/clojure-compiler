;; Lazy concat, interleave, interpose, partition, partition-by, distinct,
;; flatten and drop-last over 2 000 items, or 500 for the costlier
;; per-item apply concat and flatten, under GC stress: the GC-stress sibling
;; of lazy-concat-family-large (ADR-0028 G5, #1479).

(def big (range 2000))
(def medium (range 500))
(prn (count (concat big big)))
(prn (count (apply concat (map vector medium))))
(prn (count (interleave big big)))
(prn (count (interpose 0 big)))
(prn (count (partition 2 big)))
(prn (count (partition-by #(quot % 10) big)))
(prn (count (distinct (map #(mod % 1000) big))))
(prn (count (flatten (map vector medium medium))))
(prn (count (drop-last 10 big)))
