(ns macros.expansion-numbers)

;; Each macro computes numbers while it expands, in the build-time interpreter,
;; and returns them as literals (#995).

(defmacro longify
  "test.check's random.clj: a long written in the java 0x syntax."
  [num]
  (if (> num Long/MAX_VALUE)
    (-> num
        (- 18446744073709551616N)
        (long)
        (bit-or -9223372036854775808))
    num))

(defmacro big-arithmetic []
  [(- 18446744073709551616N 1)
   (+ 1N Long/MAX_VALUE)
   (* 3N 4)
   (- Long/MIN_VALUE 1N)
   (> 9223372036854775808N Long/MAX_VALUE)
   (< -9223372036854775809N Long/MIN_VALUE)
   (= 5N 5)
   (long 42N)])

(defmacro bits []
  [(bit-or 12 3) (bit-and 12 10) (bit-xor 12 10) (bit-not 7)
   (bit-shift-left 1 62) (bit-shift-right -16 2)
   (unsigned-bit-shift-right -16 60)
   (-> Long/MIN_VALUE (bit-shift-right 3) (bit-not))])

(defmacro conversions []
  [(long 3.9) (long -3.9) (double 3) (num 5) (double 1.5)])

(defmacro sequences []
  [(vec (repeat 3 :x)) (vec (mapcat (fn [x] [x x]) [1 2]))
   (vec (butlast [1 2 3])) (butlast [1]) (vec (repeat 0 :y))])

(println (longify 0x9e3779b97f4a7c15) (longify 0xbf58476d1ce4e5b9) (longify 42))
(println (big-arithmetic))
(println (bits))
(println (conversions))
(println (sequences))
