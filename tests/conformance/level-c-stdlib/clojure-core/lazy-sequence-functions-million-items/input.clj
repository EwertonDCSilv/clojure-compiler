;; Lazy map, filter, remove, keep, map-indexed, mapcat and take-nth over a
;; million items (ADR-0028 G4).

;; A million items: realizing one element costs bounded stack
(def big (range 1000000))
(prn (count (map inc big)))
(prn (reduce + (filter even? (map inc big))))
(prn (last (remove odd? big)))
(prn (count (keep (fn [x] (when (odd? x) x)) big)))
(prn (nth (map-indexed + big) 999999))
(prn (count (mapcat (fn [x] [x x]) big)))
(prn (count (take-nth 3 big)))
(prn (count (map + big big)))
