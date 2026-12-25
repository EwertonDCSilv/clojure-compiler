;; A StringBuilder is a CharSequence (#1293): count, seq, first, rest, nth and
;; empty? read its UTF-16 units at the moment of the call.
(let [sb (StringBuilder. "ab")]
  (prn (count sb) (.length sb) (seq sb) (first sb) (rest sb) (nth sb 1) (nth sb 5 :none)
       (empty? sb))
  (prn (try (nth sb 5) (catch StringIndexOutOfBoundsException e (.getMessage e))))
  (.append sb "😀d")
  (prn (count sb) (into [] sb) (apply str (reverse sb)) (map int (seq sb)) (reduce str "" sb)))

(let [empty-sb (StringBuilder.)]
  (prn (count empty-sb) (seq empty-sb) (first empty-sb) (rest empty-sb) (empty? empty-sb)))
