(ns conformance.pprint-formatter-out
  (:require [clojure.pprint :as pp]))

;; formatter-out logical blocks with fill and linear newlines at the right
;; margin and with-pprint-dispatch, as clojure.data.json's pprint uses them.
(defn- dispatch [x]
  (cond
    (nil? x) (print "null")
    (map? x) ((pp/formatter-out "~<{~;~@{~<~w:~_~w~:>~^, ~_~}~;}~:>")
              (for [[k v] x] [(name k) v]))
    (sequential? x) ((pp/formatter-out "~<[~;~@{~w~^, ~:_~}~;]~:>") x)
    :else (pr x)))

(defn- show [x]
  (pp/with-pprint-dispatch dispatch (pp/pprint x)))

(show {:a 1 :b [1 2 "x"] :c nil :d {:e true}})
(show [])
(show 42)
(show (range 40))
(show {:long-key-number-one (range 10) :long-key-number-two {:nested-key "a long string value here"}})
(show [(range 30) {:k (range 25)} "tail"])
(show (vec (repeat 3 {:alpha "aaaaaaaaaaaaaaaa" :beta "bbbbbbbbbbbbbbbbbbbbb" :gamma [1 2 3]})))
(println (pp/write [1 2] :stream nil :dispatch dispatch))
