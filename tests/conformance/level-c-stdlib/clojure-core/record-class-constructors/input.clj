(ns c.clojure-core.record-class-constructors)

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(defrecord FooBar [a])
(defrecord Pair [left right])
(defprotocol HasValue (value-of [x]))
(deftype Cell [value] HasValue (value-of [_] value))

(show (:a (FooBar. 0)) (:a (new FooBar 1)) (:a (->FooBar 2)))
(show (= (FooBar. 3) (->FooBar 3) (new FooBar 3)) (record? (FooBar. 4)))
(show (instance? FooBar (FooBar. 5)) (instance? FooBar (new FooBar 6)))
(let [p (Pair. :l :r)
      q (new Pair [1 2] {:k 3})]
  (show (:left p) (:right p) (:left q) (:right q) (count q)))
(show (into (sorted-map) (assoc (Pair. 1 2) :extra 3)))
(show (map (comp :a #(FooBar. %)) [7 8]) (mapv (fn [x] (:a (new FooBar x))) [9]))
(show (value-of (Cell. 10)) (value-of (new Cell 11)) (value-of (->Cell 12)))
(show (instance? Cell (new Cell 13)))
(let [new-local (fn [x] (* 2 x))]
  (show (new-local 7)))
(show '(new FooBar 1) '(FooBar. 1))
