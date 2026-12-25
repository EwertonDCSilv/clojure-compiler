(ns conformance.spec-alpha-members)

;; The members clojure.spec.alpha uses: a multimethod's .getMethod and
;; .dispatchFn on the value of its Var, as multi-spec reads it, and
;; bounded-count.
(defmulti area :shape)
(defmethod area :square [m] (* (:s m) (:s m)))
(def mm-var #'area)
(let [mm @mm-var]
  (println (some? (.getMethod mm :square)) (nil? (.getMethod mm :circle))
           ((.dispatchFn mm) {:shape :square}) ((.getMethod mm :square) {:s 3})))

(defmulti describe identity)
(defmethod describe :default [x] [:default x])
(println ((.getMethod describe :anything) 1) ((.dispatchFn describe) 5))

(println (bounded-count 3 (range)) (bounded-count 10 [1 2]) (bounded-count 2 '(1 2 3 4))
         (bounded-count 0 nil) (bounded-count 5 {:a 1 :b 2}) (bounded-count 2 "abc")
         (bounded-count 2 (map inc [1 2 3])))
(println (counted? [1]) (counted? {}) (counted? #{}) (counted? '(1))
         (counted? nil) (counted? "a") (counted? (map inc [1])))
