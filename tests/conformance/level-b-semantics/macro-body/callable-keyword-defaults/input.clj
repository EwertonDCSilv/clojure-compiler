(defmacro keyword-default []
  (list 'quote [(:k {:k 1}) (:k {} :missing)
                ('key {'key 2}) ('key {} :missing)
                (mapv :k [{:k 3} {}]) (apply :k [{} :missing])]))
(println (keyword-default))
(println (try (apply :k [{} :missing :surplus])
              (catch clojure.lang.ArityException _ :arity)))
