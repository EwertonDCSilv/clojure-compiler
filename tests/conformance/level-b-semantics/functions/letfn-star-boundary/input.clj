(ns functions.letfn-star-boundary)

(prn (letfn* [] :empty))
(prn (letfn* [f (fn g [n] (if (pos? n) (g (dec n)) :done))] (f 3)))
(prn (letfn* [f (fn* ([x] x) ([x y] (+ x y)))] [(f 1) (f 1 2)]))
(prn (letfn* [f (clojure.core/fn [& xs] (count xs))] (f 1 2 3)))
(prn (letfn* [f (fn [] :outer)] (letfn* [f (fn [] :inner)] (f))))
