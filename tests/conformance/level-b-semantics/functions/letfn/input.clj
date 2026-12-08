(ns b.functions.letfn
  (:require [clojure.string :as str]))

;; letfn: local functions visible to the body and to each other.

;; Mutual recursion.
(println (letfn [(my-even? [n] (if (zero? n) true (my-odd? (dec n))))
                 (my-odd? [n] (if (zero? n) false (my-even? (dec n))))]
           [(my-even? 10) (my-odd? 7) (my-even? 3) (map my-odd? (range 4))]))

;; Multiple arities, self-recursion and recur inside a local function.
(println (letfn [(sum ([xs] (sum 0 xs))
                      ([acc xs] (if (seq xs) (recur (+ acc (first xs)) (rest xs)) acc)))
                 (fact [n] (if (< n 2) 1 (* n (fact (dec n)))))]
           [(sum [1 2 3 4]) (sum 10 [5]) (fact 10)]))

;; Closures over enclosing locals, functions as values, and shadowing.
(defn form-encoder [encoding]
  (letfn [(encode [x] (str (name x) "@" encoding))
          (encode-param [k v] (str (encode k) "=" (encode v)))]
    (fn [params] (str/join "&" (map (fn [[k v]] (encode-param k v)) params)))))
(println ((form-encoder "utf8") [[:a "1"] [:b "2"]]))
(let [up (fn [_] :outer)]
  (println (letfn [(up [n] (+ n 100))] (up 1)) (up 1)))
(println (letfn [] :empty) (letfn [(f [] :no-body-use)] :body-ignores-f))

;; Destructuring parameters and variadic arities.
(println (letfn [(pair-sum [[a b]] (+ a b))
                 (total [& xs] (reduce + (map pair-sum xs)))]
           (total [1 2] [3 4] [5 6])))

;; Mutual recursion carrying an accumulator.
(println (letfn [(ping [n acc] (if (zero? n) acc (pong (dec n) (conj acc :ping))))
                 (pong [n acc] (if (zero? n) acc (ping (dec n) (conj acc :pong))))]
           (ping 5 [])))
