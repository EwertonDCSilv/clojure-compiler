(ns app.main)

;; `extend` with method maps computed at run time, as loom writes
;; `(extend BasicEditableGraph Graph (merge default-all default-unweighted))`,
;; and an `extend` inside a function, which registers when it runs (#1274).
(defprotocol P (f [x]) (g [x y]))

(def impl {:f (fn [x] [:f x])})
(def more {:g (fn [x y] [:g x y])})

(defrecord Graph [nodes])

(extend String P (merge impl more))
(extend Graph P (assoc impl :g (fn [x y] (conj (:nodes x) y))))

(defn install! [] (extend clojure.lang.Keyword P (assoc impl :g (fn [x y] [:kw y]))))

(println (f "a") (g "a" 1) (satisfies? P :k) (g (->Graph [1]) 2))
(install!)
(println (f :k) (g :k 2) (satisfies? P :k))
(extend Long P impl)
(println (f 1) (try (g 1 2) (catch IllegalArgumentException e (.getMessage e))))
