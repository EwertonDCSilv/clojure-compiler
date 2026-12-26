;; Gabriel's CTAK: TAK that returns each result by a non-local exit.
(defn ctak-aux [x y z]
  (if (not (< y x))
    (throw (ex-info "ctak" {:v z}))
    (ctak-aux
     (try (ctak-aux (dec x) y z) (catch clojure.lang.ExceptionInfo e (:v (ex-data e))))
     (try (ctak-aux (dec y) z x) (catch clojure.lang.ExceptionInfo e (:v (ex-data e))))
     (try (ctak-aux (dec z) x y) (catch clojure.lang.ExceptionInfo e (:v (ex-data e)))))))
(defn ctak [x y z] (try (ctak-aux x y z) (catch clojure.lang.ExceptionInfo e (:v (ex-data e)))))
(println (loop [i 0 acc 0] (if (< i 40) (recur (inc i) (+ acc (ctak 18 12 6))) acc)))
