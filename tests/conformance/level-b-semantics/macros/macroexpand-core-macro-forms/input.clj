;; macroexpand-1 of the shared core macros returns the JVM's one-step forms
;; (#1153, #1232, #1251): `case*` tables, ratio, BigInt and BigDecimal
;; constants included, `letfn*`, `areduce`, `declare` and the JVM's names of
;; generated locals; `case*` and `letfn*` are special forms and expand to
;; themselves. Those locals are renamed `name#`, since their numbers
;; differ.
(ns macroexpand-forms
  (:require [clojure.walk :as walk]))

(defn- generated [sym]
  (when (symbol? sym)
    (second (re-find #"^(.+?)__\d+(?:__auto__)?$" (name sym)))))

(defn- normalize [form]
  (walk/postwalk #(if-let [base (generated %)] (symbol (str base "#")) %) form))

(defmacro shapes []
  (list 'quote
        (mapv (comp normalize macroexpand-1)
              ['(when a b c) '(when-not a b) '(if-not a b c) '(if-not a b)
               '(cond a b c d) '(cond a b :else d) '(cond) '(and) '(and a) '(and a b c)
               '(or) '(or a b) '(-> a (b c) d) '(->> a (b c) d)
               '(if-let [x a] b c) '(when-let [x a] b c) '(if-some [x a] b c)
               '(when-some [x a] b c) '(as-> a x (b x) (c x))
               '(when-first [x a] b) '(while a b) '(let [a 1] a) '(loop [a 1] a)
               '(fn [a] a) '(fn f ([a] a) ([a b] b))
               '(case a 1 b c) '(case a 1 x -7 y 1000000 z) '(case a :k 1 :j 2)
               '(case a "s" 1 :k 2 3 3) '(case a (1 2) :low 3 :mid) '(case a "Aa" 1 "BB" 2 d)
               '(case a x 1 (y z) 2 d) '(case a nil 1 true 2 \c 3 d) '(case a [1 2] :v d)
               '(case a) '(case a d) '(letfn [(f [x] (g x)) (g ([y] y) ([y z] z))] (f 1))
               '(declare a b) '(dotimes [i n] b) '(doto x (a 1) b) '(condp = x 1 a 2 b c)
               '(condp = x 1 :>> f c) '(cond-> x a b c d) '(some-> x a b)
               '(case a 1/2 x d) '(case a 1N x d) '(case a 1.5M x d)
               '(case a 2/4 x 1N z 2.50M w 1e3M v d) '(case a 12345678901234567890N x 2 y d)
               '(case a 1N x 4/2 y d) '(areduce a i acc 0 (+ acc i))
               '(case* a 0 0 d {1 [1 x]} :compact :int) '(letfn* [f (fn* f [x] x)] (f 1))])))

(doseq [form (shapes)] (prn form))

(defmacro full []
  (list 'quote (normalize [(macroexpand '(when-let [x 1] x)) (macroexpand '(or))
                          (walk/macroexpand-all '(when (and a (or)) (-> b c)))])))

(prn (full))
