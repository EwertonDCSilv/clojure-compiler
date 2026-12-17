(ns user)

;; Protocol dispatch treats lazy seqs as clojure.lang.ISeq (#977).
(defprotocol Shape (shape [x]))
(extend-protocol Shape
  clojure.lang.ISeq (shape [_] :seq)
  Object (shape [_] :object))

(println (shape (lazy-seq [1 2 3])))
(println (shape (lazy-seq nil)))
(println (shape (map inc [1 2])))
(println (shape (map inc [])))
(let [realized (lazy-seq [1 2])]
  (dorun realized)
  (println (realized? realized) (shape realized)))
(println (shape (iterate inc 0)) (shape (repeat :x)))
(println (shape '(1)) (shape [1]) (shape "s"))
(println (satisfies? Shape (lazy-seq nil)))

;; A concrete LazySeq extension takes precedence over the ISeq one.
(defprotocol Kind (kind [x]))
(extend-protocol Kind
  clojure.lang.LazySeq (kind [_] :lazy)
  clojure.lang.ISeq (kind [_] :seq)
  Object (kind [_] :object))

(println (kind (lazy-seq [1])) (kind (for [x [1]] x)) (kind '(1)) (kind 1))

;; Without an ISeq or Object extension a lazy seq satisfies nothing.
(defprotocol Listy (listy [x]))
(extend-protocol Listy clojure.lang.PersistentVector (listy [_] :vector))
(println (satisfies? Listy (lazy-seq [1])) (satisfies? Listy [1]))
