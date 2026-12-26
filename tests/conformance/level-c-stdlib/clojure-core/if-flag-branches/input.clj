;; Tests of `if` that branch on the flag of a comparison or predicate (#1161):
;; the fixnum fast path, the runtime or compiled-core slow path for other
;; numbers and non-numbers, the truthiness of values that are not booleans,
;; and `not`, `and`, `or`, `when`, `cond` and nested tests.
(defn outcome [f]
  (try (f)
       (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(def fix-max 4611686018427387903)
(def fix-min -4611686018427387904)

;; only nil and false are false
(defn truth [x] (if x :then :else))
(prn (map truth [0 () "" [] {} :k 'x 0.0 false nil true (Object.)]) )

(defn compare-all [x y]
  [(if (< x y) 1 0) (if (<= x y) 1 0) (if (> x y) 1 0) (if (>= x y) 1 0)])
(prn (compare-all 1 2) (compare-all 2 2) (compare-all 3 2) (compare-all -1 -2))
(prn (compare-all fix-max fix-min) (compare-all fix-min fix-max) (compare-all fix-max fix-max))
;; numbers that are not fixnums take the runtime comparison
(prn (compare-all 1.5 2) (compare-all 2 1.5) (compare-all 3N 3) (compare-all 0.5 (/ 1.0 3)))
(prn (compare-all 9223372036854775807 fix-max) (compare-all -9223372036854775808 fix-min))
(prn (compare-all ##NaN 1) (compare-all 1 ##NaN) (compare-all (byte 3) 4))
(prn (outcome #(if (< 1 "2") 1 0)) (outcome #(if (> nil 1) 1 0)))

;; the same comparisons as values stay booleans
(prn [(< 1 2) (<= 3 2) (> 1.5 1) (>= 2N 3)] (map class [(< 1 2) (> 2 1.0)]))

(defn preds [x]
  [(if (nil? x) 1 0) (if (some? x) 1 0) (if (true? x) 1 0) (if (false? x) 1 0)
   (if (not x) 1 0) (if (identical? x x) 1 0) (if (identical? x :k) 1 0)])
(prn (preds nil) (preds false) (preds true) (preds 0) (preds :k) (preds "s"))

(defn signs [x]
  [(if (pos? x) 1 0) (if (neg? x) 1 0) (if (== x 0) 1 0) (if (== x x) 1 0)])
(prn (signs 0) (signs 1) (signs -1) (signs fix-max) (signs fix-min))
(prn (signs 9223372036854775807) (signs -9223372036854775808) (signs 2.5) (signs -0.0))
(prn (signs 3N) (signs -0.5) (signs (byte -3)))
(prn (outcome #(if (pos? "a") 1 0)) (outcome #(if (neg? nil) 1 0)) (outcome #(if (== :a 1) 1 0)))

;; and, or, when, cond, nested tests
(defn in-range [x lo hi] (if (and (<= lo x) (< x hi)) :in :out))
(prn (map #(in-range % 0 10) [-1 0 5 9 10 2.5 10N]))
(defn outside [x lo hi] (if (or (< x lo) (>= x hi)) :out :in))
(prn (map #(outside % 0 10) [-1 0 5 9 10 2.5 10N]))
(defn mixed [x] (if (and (some? x) (not (false? x)) (or (nil? x) (pos? x))) :yes :no))
(prn (map mixed [nil false 0 1 -1 1.5]))
(defn and-value [x] (if (and x (pos? x)) :pos :other))
(prn (map and-value [nil false 1 -1]))
(defn or-value [x y] (if (or x y) [:some x y] :none))
(prn (or-value nil 1) (or-value false nil) (or-value 0 nil))
(prn (and (< 1 2) (> 3 2)) (and (< 1 2) (> 2 3)) (or (< 2 1) (> 3 2)) (or (< 2 1) nil))
(defn classify [x]
  (cond (neg? x) :neg (== x 0) :zero (< x 10) :small :else :large))
(prn (map classify [-5 0 3 10 1e3 -0.5]))
(defn nested [x] (if (if (< x 0) (> x -10) (< x 10)) :near :far))
(prn (map nested [-20 -5 0 5 20]))
(defn bound [x] (if (let [y (* 2 x)] (< y 10)) :small :big))
(prn (map bound [1 5 6]))
(defn when-test [x] (when (and (< 0 x) (not (== x 5))) x))
(prn (map when-test [0 1 5 6]))
(prn (let [n (count (filter #(if (and (pos? %) (< % 100)) true false) (range -50 150)))] n))

;; a counted loop over fixnums, the shape of the lisp-bench `loop` case
(prn (loop [i 0 acc 0]
       (if (< i 100000)
         (recur (inc i) (if (or (== (bit-and i 3) 0) (neg? i)) (+ acc i) acc))
         acc)))
