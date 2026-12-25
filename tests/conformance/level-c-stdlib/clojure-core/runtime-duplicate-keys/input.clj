;; Keys that are equal at run time: hash-map and hash-set keep one entry, the
;; last value winning, while map and set literals throw IllegalArgumentException
;; `Duplicate key: k`, as on the JVM (#1082).
(defn literal-error
  "Evaluates thunk `f` and reports the duplicate-key exception it throws."
  [f]
  (try (f) (catch IllegalArgumentException e [:iae (ex-message e)])))

(prn (hash-map 1 :a 1 :b) (count (hash-map :k 1 :k 2)) (hash-map :k 1 :k 2 :j 3))
(prn (count (hash-map () 1 (lazy-seq nil) 2)) (count (hash-set 1 1 2)) (hash-set :a :a))
(let [x 1 y 1 s "s" n nil]
  (prn (literal-error (fn [] {x :a y :b})))
  (prn (literal-error (fn [] {s 1 (str "s") 2})))
  (prn (literal-error (fn [] {n 1 nil 2})))
  (prn (literal-error (fn [] #{x y})))
  (prn (literal-error (fn [] #{:k (keyword "k")})))
  (prn (literal-error (fn [] {[1] :v (vec (list 1)) :w}))))
(let [x 1 y 2]
  (prn {x :a y :b} #{x y} (count {x 1 y 2 :c 3}) (get {x :a y :b} 2)))
(prn (into {} (map vector [1 1 2] [:a :b :c])) (apply hash-map [1 :a 1 :b]))
