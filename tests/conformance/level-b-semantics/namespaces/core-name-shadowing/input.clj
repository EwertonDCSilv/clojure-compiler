;; A program definition named like a core function leaves clojure.core/x alone (#982).
(ns main
  (:refer-clojure :exclude [list + str = conj vector inc first get concat seq]))

(defn list [g] [:gen g])
(defn + [a] [:plus a])
(defn str [a] [:str a])
(defn = [a] [:eq a])
(defn conj [a] [:conj a])
(defn vector [a] [:vector a])
(defn inc [a b] [:inc a b])
(defn first [a b] [:first a b])
(defn get [a] [:get a])
(defn concat [a] [:concat a])
(defn seq [a] [:seq a])

;; Syntax-quote output names clojure.core/seq, concat and list at expansion time.
(defmacro pair-of [x] `(clojure.core/vector ~x ~@[x]))

(defn call-each [f xs] [(f) (apply f xs)])
(defn call3 [f a b c] (f a b c))

(prn (call-each clojure.core/list [1 2]) (list 1))
(prn (call3 clojure.core/list 1 2 3) (call3 clojure.core/vector 1 2 3))
(prn (call3 clojure.core/+ 1 2 3) (call3 clojure.core/str 1 2 3))
(prn (call3 clojure.core/= 1 1 1) (call3 clojure.core/= 1 1 2))
(prn (call3 clojure.core/conj [] 1 2) (clojure.core/conj [0] 1))
(prn (clojure.core/inc 1) (map clojure.core/inc [1 2]) (clojure.core/first [5 6]))
(prn (clojure.core/get {:a 1} :a) (apply clojure.core/+ [1 2 3]) (reduce clojure.core/+ [1 2 3]))
(prn (list 1) (+ 1) (str 1) (= 1) (conj 1) (vector 1))
(prn (inc 1 2) (first 1 2) (get 1))
(prn (pair-of 3) (concat 1) (seq 1))
