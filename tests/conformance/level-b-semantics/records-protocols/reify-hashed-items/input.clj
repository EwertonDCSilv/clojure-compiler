;; Native collections hash and compare reified items with their hasheq and
;; equals methods.
(defn point [x y]
  (reify
    clojure.lang.IHashEq
    (hasheq [_] (+ (* 31 x) y))
    Object
    (equals [this other] (= (hash this) (hash other)))))

(let [items [(point 1 2) (point 1 2) (point 2 1)]]
  (println (count (set items)) (count (distinct items)))
  (println (count (frequencies items)) (count (group-by hash items))))
