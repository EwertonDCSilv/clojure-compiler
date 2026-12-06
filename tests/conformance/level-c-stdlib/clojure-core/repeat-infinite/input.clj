;; Shape of io.pedestal.http.route.path: (interleave (repeat "/") parts).
(defn path-string [parts] (apply str (interleave (repeat "/") parts)))
(println (path-string ["users" "id"]) (pr-str (path-string [])))
(println (take 3 (repeat :a)) (take 0 (repeat :a)) (interleave [1 2 3] (repeat nil)))
(println (map vector [1 2] (repeat 0)) (mapv + [1 2 3] (repeat 10)) (zipmap [:a :b] (repeat 0)))
(let [r (repeat "x")]
  (println (first r) (first (next r)) (first (rest (rest r))) (seq? r) (sequential? r)
           (some? (seq r)) (empty? r)))
