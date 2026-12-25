;; The 32-bit unchecked operations with the JVM's wrap-around and argument
;; coercion, `num`, and `clojure.walk/keywordize-keys` (#1271), as instaparse,
;; math.numeric-tower and inflections call them.
(ns c.core.unchecked-int
  (:require [clojure.walk :refer [keywordize-keys]]))

(defn attempt [f & args]
  (try (apply f args)
       (catch ArithmeticException e [:arithmetic (.getMessage e)])
       (catch ClassCastException _ :class-cast)))

(prn (attempt unchecked-add-int Integer/MAX_VALUE 1) (attempt unchecked-add-int 1 2)
     (attempt unchecked-add-int 2147483648 1) (attempt unchecked-add-int 1.9 1))
(prn (attempt unchecked-subtract-int Integer/MIN_VALUE 1) (attempt unchecked-subtract-int 5 7)
     (attempt unchecked-multiply-int 65536 65536) (attempt unchecked-multiply-int 46341 46341)
     (attempt unchecked-multiply-int -3 4))
(prn (attempt unchecked-negate-int Integer/MIN_VALUE) (attempt unchecked-negate-int 5)
     (attempt unchecked-dec-int Integer/MIN_VALUE) (attempt unchecked-dec-int 0)
     (attempt unchecked-inc-int Integer/MAX_VALUE))
(prn (attempt unchecked-divide-int 7 2) (attempt unchecked-divide-int -7 2)
     (attempt unchecked-divide-int Integer/MIN_VALUE -1) (attempt unchecked-divide-int 1 0))
(prn (attempt unchecked-remainder-int 7 2) (attempt unchecked-remainder-int -7 2)
     (attempt unchecked-remainder-int Integer/MIN_VALUE -1) (attempt unchecked-remainder-int 1 0))
(prn (num 1) (num 1.5) (num nil) (num 2N) (attempt num "a") (attempt num :k)
     (= (map num [1 2]) [1 2]))
(prn (keywordize-keys {"a" 1 "b" {"c" [{"d" 2}]} :e 3 1 "x"})
     (keywordize-keys [{"k" {"n" nil}}]) (keywordize-keys nil))
