(ns c.clojure-core.dotimes-while-long-identical)

;; Shapes from clj-commons.pretty-impl (padding with dotimes), clj-commons.ansi and
;; clj-commons.format.exceptions (long coercion), io.pedestal.interceptor.chain
;; (identical? on the error and the bindings map) and route matchers (while).

(defn padding [n]
  (let [sb (StringBuilder.)]
    (dotimes [_ n]
      (.append sb " "))
    (str "[" (.toString sb) "]")))

(println (padding 3) (padding 0) (padding -2))

(let [seen (atom [])]
  (println (dotimes [i 4] (swap! seen conj (* i i))))
  (println @seen))

(let [n (atom 5)
      steps (atom [])]
  (println (while (pos? @n)
             (swap! steps conj @n)
             (swap! n - 2)))
  (println @steps @n))

(println (long 42) (long -7) (long \a) (long 3.99) (long -3.99) (mapv long [1 2.5]))

(let [m {:a 1}
      e (ex-info "boom" {})
      v [1 2]]
  (println (identical? m m) (identical? m {:a 1}) (identical? e e)
           (identical? e (ex-info "boom" {})) (identical? v v) (identical? nil nil)
           (identical? :k :k) (identical? 1 1) (identical? true true) (identical? nil false)))

(println (repeat 3 :x) (repeat 0 :x) (repeat -1 :x) (count (repeat 5 nil))
         (apply str (repeat 3 "ab")) (vec (repeat 2 [1])))
