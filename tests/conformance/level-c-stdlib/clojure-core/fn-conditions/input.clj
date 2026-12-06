(ns c.fn-conditions)

(defn half
  "Halves an even number."
  [n]
  {:pre [(integer? n) (even? n)]
   :post [(= n (* 2 %))]}
  (quot n 2))

(defn bad-post [n]
  {:post [(pos? %)]}
  (dec n))

(defn only-map [n] {:pre [(pos? n)]})

(defn keyed [{:keys [a b]}]
  {:pre [(< a b)]}
  (- b a))

(defn arities
  ([x] {:pre [(string? x)]} (str x "!"))
  ([x y] {:post [(vector? %)]} [x y]))

(defn ignored [n] {:doc "plain"} (inc n))

(defn failure [f]
  (try (f) (catch Throwable e (ex-message e))))

(defn -main []
  (println (half 10) (keyed {:a 1 :b 4}) (arities "a") (arities 1 2) (ignored 1))
  (println (only-map -1))
  (println (failure #(half 7)))
  (println (failure #(half "x")))
  (println (failure #(bad-post 1)))
  (println (failure #(keyed {:a 5 :b 4})))
  (println (failure #(arities 1)))
  (println ((fn [x] {:pre [(odd? x)]} (* x x)) 3))
  (println (failure (fn [] ((fn named [x] {:post [(nil? %)]} x) 2)))))

(-main)
