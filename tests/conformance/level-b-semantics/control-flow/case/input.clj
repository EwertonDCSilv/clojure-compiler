(ns b.control-flow-case)

(defn kind [x]
  (case x
    1 :one
    (2 3) :two-or-three
    "s" :string
    :k :keyword
    foo :symbol
    nil :nil
    [1 2] :vector
    :default))

(defn strict [x]
  (case x :a 1 :b 2))

(defn -main []
  (println (kind 1) (kind 3) (kind "s") (kind :k) (kind 'foo) (kind nil) (kind [1 2]) (kind 99))
  (println (strict :b) (try (strict :zz) (catch Exception e (ex-message e))))
  (println (case (do (println "evaluated once") :x) :x :hit :miss)))
(-main)
