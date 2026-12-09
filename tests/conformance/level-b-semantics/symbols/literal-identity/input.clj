(ns b.symbols.literal-identity)

(defrecord Point [x y])

(defn kw [] :shared/key)
(defn sym [] 'shared/sym)

;; The same keyword literal, in one or several functions, is one object.
(println (identical? :a :a) (identical? (kw) (kw)) (identical? (kw) :shared/key))
;; Equality and printing are unchanged.
(println (= (sym) 'shared/sym) (kw) (sym))
;; Literals as map keys, record fields and in loops.
(println (get {:a 1 :b 2} :b) (:x (->Point 1 2)) (:y (map->Point {:x 3 :y 4})))
(println (loop [i 0 acc []] (if (< i 3) (recur (inc i) (conj acc :k)) acc)))
(println (count (filter #(identical? % :k) (repeat 5 :k))))
;; A keyword built at run time is equal to the literal.
(println (= (keyword "shared" "key") :shared/key) (= (symbol "shared" "sym") 'shared/sym))
