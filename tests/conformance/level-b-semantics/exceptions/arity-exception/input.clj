(ns b.exceptions.arity-exception)

(defn two
  "Takes exactly two arguments."
  [a b]
  [a b])

(defn at-least-one
  "Takes one or more arguments."
  [x & more]
  (cons x more))

(defn arity-error
  "Applies `f` to `args` and reports the exception class and message."
  [f & args]
  (try (apply f args) :no-error
       (catch clojure.lang.ArityException e [:arity (ex-message e)])
       (catch IllegalArgumentException e [:iae (ex-message e)])))

(defn -main []
  (prn (try (apply (fn [x] x) []) (catch clojure.lang.ArityException _ :arity)))
  (prn (try (apply (fn [x & r] x) []) (catch clojure.lang.ArityException _ :arity)))
  (prn (try (apply :k []) (catch IllegalArgumentException _ :iae)))
  (prn (arity-error two 1))
  (prn (arity-error two 1 2 3))
  (prn (arity-error at-least-one))
  (prn (arity-error :k))
  (prn (arity-error :k {} 1 2))
  (prn (arity-error {}))
  (prn (arity-error {:a 1} :a 2 3))
  (prn (arity-error #{1}))
  (prn (arity-error [1]))
  (prn (arity-error 'sym))
  (let [e (try (apply two [1]) (catch Exception e e))]
    (prn (instance? IllegalArgumentException e) (instance? clojure.lang.ArityException e)
         (.getName (class e))))
  (prn (apply two [1 2]) (apply at-least-one [1 2 3])))
(-main)
