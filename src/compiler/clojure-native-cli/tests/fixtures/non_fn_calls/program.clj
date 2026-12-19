;; #963: calling a value that is not a function throws the JVM's catchable
;; exception instead of terminating the program.
(defn try-call [f & args]
  (try (apply f args) (catch Exception e [(class e) (ex-message e)])))
(doseq [x [1 "s" 2.5 true (lazy-seq [1])]]
  (println (try-call (identity x) 1)))
(println (first (try-call (identity nil) 1)))
(println (try ((identity 1)) (catch ClassCastException _ :cce)))
(println (try (map (identity "f") [1]) (first (map (identity "f") [1]))
              (catch ClassCastException e (subs (ex-message e) 0 22))))
(println (try (:k 1 2) (catch Exception _ :not-reached)) ((identity :k) {:k 3}))
