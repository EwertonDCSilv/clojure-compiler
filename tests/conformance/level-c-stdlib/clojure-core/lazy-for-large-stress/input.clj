;; Lazy for over nested collections under GC stress: the GC-stress sibling
;; of lazy-for-large (ADR-0028 G6, #1479).

(prn (count (for [i (range 10000) :when (odd? i)] i)))
(prn (count (for [i (range 100) j (range 10)] (+ i j))))
(prn (count (for [i (range 1000) j [1]] j)))
