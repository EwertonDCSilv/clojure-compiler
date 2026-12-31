;; Lazy map, filter, remove, keep, map-indexed, mapcat and take-nth over
;; 3 000 items under GC stress: the GC-stress sibling of
;; lazy-sequence-functions-million-items (ADR-0028 G4, #1479).

;; Realizing one element costs bounded stack
(def big (range 3000))
(prn (count (map inc big)))
(prn (reduce + (filter even? (map inc big))))
(prn (last (remove odd? big)))
(prn (count (keep (fn [x] (when (odd? x) x)) big)))
(prn (nth (map-indexed + big) 2999))
(prn (count (mapcat (fn [x] [x x]) big)))
(prn (count (take-nth 3 big)))
(prn (count (map + big big)))
