;; Lazy map, filter, remove, keep, map-indexed, mapcat and take-nth (ADR-0028 G4).

;; Infinite sources
(prn (take 3 (map inc (range))))
(prn (first (filter odd? (iterate inc 0))))
(prn (take 3 (remove even? (range))))
(prn (take 3 (keep (fn [x] (when (zero? (mod x 3)) (* x x))) (iterate inc 1))))
(prn (take 3 (map-indexed vector (repeat :x))))
(prn (take 5 (mapcat (fn [x] [x (- x)]) (iterate inc 1))))
(prn (take 4 (take-nth 3 (range))))
(prn (take 3 (map + (range) (iterate inc 10))))
(prn (map vector [1 2 3] '(a b) (range)))
(prn (take 2 (map list (range) (range 10 20) (repeat :z))))

;; Empty and nil collections
(prn (map inc []) (map inc nil) (map + [] [1 2]))
(prn (filter odd? nil) (filter odd? [2 4]) (seq (filter odd? [2 4])))
(prn (remove odd? []) (keep identity nil) (map-indexed vector nil))
(prn (mapcat identity nil) (mapcat identity [[] nil []]) (take-nth 2 nil))
(prn (seq? (map inc [1])) (seq? (filter odd? [])) (sequential? (keep identity [])))

;; Side effects happen on realization, once per item
(def log (atom []))
(defn traced [x] (swap! log conj x) x)
;; A function call evaluates every argument before printing (see #1011).
(defn show [x & xs] (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))
(def mapped (map (fn [x] (* 10 (traced x))) '(1 2 3 4)))
(show @log)
(show (first mapped) @log)
(show (second mapped) @log)
(show (doall mapped) @log)
(show mapped @log)

(reset! log [])
(def kept (filter odd? (map traced '(1 2 3 4 5 6))))
(show @log)
(show (first kept) @log)
(show (second kept) @log)

(reset! log [])
(def removed (remove odd? (map traced (iterate inc 1))))
(show @log (first removed) @log)

(reset! log [])
(def keyed (keep (fn [x] (when (even? (traced x)) x)) '(1 2 3 4)))
(show @log (first keyed) @log)

(reset! log [])
(def indexed (map-indexed (fn [i x] [i (traced x)]) '(:a :b :c)))
(show @log (first indexed) @log (vec indexed) @log)

(reset! log [])
(def every-other (take-nth 2 (map traced '(1 2 3 4 5))))
(show @log (first every-other) @log (vec every-other) @log)

;; Transducer arities are unchanged
(show (transduce (comp (map inc) (filter odd?) (remove #{3}) (keep #(when (> % 4) %))) conj [] (range 12)))
(show (transduce (map +) conj [] [1 2]))

;; doall and dorun force a lazy seq
(reset! log [])
(def forced (map traced '(1 2 3)))
(show (dorun forced) @log)
(reset! log [])
(show (doall 1 (map traced '(1 2 3 4))) @log)
(reset! log [])
(show (dorun 2 (map traced '(1 2 3 4))) @log)
(show (doall nil) (dorun nil))
