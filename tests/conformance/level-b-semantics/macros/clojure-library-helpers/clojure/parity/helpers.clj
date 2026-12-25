(ns clojure.parity.helpers)

(defn twice [x] (* 2 x))

(defn tagged [x] (list 'quote [:tag x]))
