(ns b.inline-method-destructuring)

;; Protocol method parameters destructure as fn parameters do (#1350).
(defprotocol Visit (visit [this x]) (visit2 [this x y]))
(defrecord R [k] Visit (visit [this {:keys [tag form]}] [k tag form]) (visit2 [_ [a b] {:keys [c]}] [a b c]))
(deftype T [k] Visit (visit [this [a & more]] [k a more]) (visit2 [_ x y] [x y]))
(extend-type String Visit (visit [s {:keys [n]}] (str s n)) (visit2 [s [a] _] (str s a)))
(extend-protocol Visit Long (visit [n [a b]] (+ n a b)) (visit2 [n x y] n))
(println (visit (->R 1) {:tag :t :form 'f}) (visit2 (->R 1) [1 2] {:c 3}))
(println (visit (T. 1) [1 2 3]))
(println (visit "s" {:n 4}) (visit2 "s" [5] nil))
(println (visit 1 [2 3]))
