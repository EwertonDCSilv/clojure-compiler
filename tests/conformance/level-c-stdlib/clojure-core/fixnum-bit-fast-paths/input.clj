;; Inline fixnum fast paths of the fixed-arity bit operations, pos?, neg? and ==
;; (#1160): results at the edges of the 63-bit fixnum range, where the fast path
;; hands a result over to the boxed Long slow path, and operands that are not
;; fixnums, which keep the compiled-core call.
(defn outcome [f]
  (try (f)
       (catch Exception e [(symbol (.getName (class e))) (ex-message e)])))

(def fix-max 4611686018427387903)
(def fix-min -4611686018427387904)

(defn ops [x y]
  [(bit-and x y) (bit-or x y) (bit-xor x y) (bit-and-not x y) (bit-not x)])
(prn (ops 12 10) (ops -1 5) (ops 0 0))
(prn (ops fix-max fix-min) (ops fix-min -1) (ops fix-max -1))

(defn shifts [x n]
  [(bit-shift-left x n) (bit-shift-right x n) (unsigned-bit-shift-right x n)])
(prn (shifts 1 61) (shifts 1 62) (shifts 1 63))
(prn (shifts 1 64) (shifts 1 -1) (shifts 5 65))
(prn (shifts -1 0) (shifts -1 1) (shifts -1 2) (shifts -1 63))
(prn (shifts fix-max 1) (shifts fix-min 1) (shifts fix-min 0))
(prn (shifts 3 61) (shifts -3 61) (shifts -2 62))
(prn (map class (shifts 1 62)) (map class (shifts -1 1)) (map class (shifts -1 2)))

(defn preds [x] [(pos? x) (neg? x) (== x 0) (== x x)])
(prn (preds 0) (preds 1) (preds -1) (preds fix-max) (preds fix-min))
(prn (preds 9223372036854775807) (preds -9223372036854775808) (preds 2.5))
(prn (preds -0.0) (preds 3N))
(prn (== 1 1.0) (== 2 2N) (== 1 2) (== fix-max (inc fix-max)) (== fix-min (dec fix-min)))

;; operands that are not fixnums take the compiled-core call
(prn (ops (byte 3) 5) (shifts (byte 1) 3) (ops 9223372036854775807 fix-max))
(prn (outcome #(bit-and 1.0 2)) (outcome #(bit-xor 1 2N)) (outcome #(bit-not "a")))
(prn (outcome #(bit-shift-left 1 2.0)) (outcome #(unsigned-bit-shift-right 1.5 1)))

;; a counted loop over fixnums, the shape of the lisp-bench `loop` case
(prn (loop [i 0 acc 0]
       (if (< i 100000)
         (recur (inc i) (+ acc (bit-and i 7) (bit-xor i 3) (bit-shift-right i 4)))
         acc)))
;; a slow-path result stays rooted across allocation
(let [big (bit-shift-left 1 62)
      ys (mapv str (range 200))]
  (prn big (count ys) (bit-or big 1)))
