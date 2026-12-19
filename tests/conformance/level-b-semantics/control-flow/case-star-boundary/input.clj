(ns control-flow.case-star-boundary)

;; "Aa" and "BB" share a hash, so the macro emits a collision bucket: its key is in
;; skip-check and its result is a condp over the colliding constants.
(defn collide [x]
  (let [g x]
    (case* g 0 1 4
           {0 [2112 (clojure.core/condp clojure.core/= g (quote "Aa") 1 (quote "BB") 2 4)],
            1 [:c 3]}
           :compact :hash-equiv #{0})))
(prn (mapv collide ["Aa" "BB" :c "Ab" 2112]))

;; Symbol tests are constants, not evaluated locals.
(defn symbols [x]
  (let [g x]
    (case* g 0 7 :none {0 [a :list], 2 [c :d], 3 [b :list], 5 [sym :s], 6 [d :d]}
           :compact :hash-equiv nil)))
(prn (mapv symbols ['a 'b 'c 'd 'sym 'other]))

;; nil, false, a double and a character under the sparse switch.
(defn scalars [x]
  (let [g x]
    (case* g 0 0 :k {0 [nil :nil], 97 [\a :ch], 1237 [false :f], 1073217536 [1.5 :dbl]}
           :sparse :hash-equiv nil)))
(prn (mapv scalars [nil false 1.5 \a true 97]))

;; Grouped integer tests share one result; the default is an expression.
(defn grouped [x]
  (let [g x] (case* g 0 0 (- g) {1 [1 :small], 2 [2 :small], 3 [3 :small], 10 [10 :ten]} :compact :int)))
(prn (mapv grouped [1 2 3 10 7]))
