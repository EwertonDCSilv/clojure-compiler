;; A reduced value is its own type, not a map, and derefs to what it wraps.
(def r (reduced 1))
(prn (reduced? r) @r (deref r) (unreduced r))
(prn (map? r) (vector? r) (= clojure.lang.Reduced (class r)))
(prn (instance? clojure.lang.Reduced r) (instance? clojure.lang.Reduced {:a 1}))
;; A map that looks like the old marker is an ordinary value.
(prn (reduced? {:cljn-reduced 1}) (unreduced {:cljn-reduced 1}))
(prn (reduce (fn [_ x] {:cljn-reduced x}) 0 [1 2]))
;; ensure-reduced wraps once.
(prn (identical? r (ensure-reduced r)) @(ensure-reduced 2) (reduced? (ensure-reduced nil)))
;; reduce stops at the first reduced value on every input shape.
(prn (reduce (fn [a x] (if (= x 3) (reduced [:stop a]) (+ a x))) 0 [1 2 3 4])
     (reduce (fn [a x] (if (= x 3) (reduced a) (+ a x))) 0 '(1 2 3 4))
     (reduce (fn [a x] (if (> x 4) (reduced a) (+ a x))) 0 (range))
     (reduce (fn [a [k v]] (if (= k :b) (reduced a) (+ a v))) 0 (sorted-map :a 1 :b 2 :c 3)))
(prn (reduce-kv (fn [a k _] (if (= k :b) (reduced (conj a k)) (conj a k))) [] (sorted-map :a 1 :b 2 :c 3))
     (reduce-kv (fn [a i _] (if (= i 1) (reduced (conj a i)) (conj a i))) [] [:x :y :z]))
;; reduce unwraps one level only, as on the JVM.
(let [inner (reduce (fn [_ x] (reduced (reduced x))) 0 [7 8])]
  (prn (reduced? inner) @inner))
;; reduced nil and reduced false are still reduced.
(prn (reduce (fn [_ _] (reduced nil)) 0 [1]) (reduce (fn [_ _] (reduced false)) 0 [1]))
