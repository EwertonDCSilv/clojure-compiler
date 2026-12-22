;; Lazy for over large and nested collections (ADR-0028 G6).

(prn (count (for [i (range 1000000) :when (odd? i)] i)))
(prn (count (for [i (range 1000) j (range 100)] (+ i j))))
(prn (count (for [i (range 100000) j [1]] j)))
