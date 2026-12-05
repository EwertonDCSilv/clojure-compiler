(ns b.namespaces-reflection)

(defn hello [] :hi)

(defn- secret [x] (* x 2))

(defn -main []
  (println ((resolve 'b.namespaces-reflection/hello)) (resolve 'b.namespaces-reflection/missing))
  (println ((requiring-resolve 'b.namespaces-reflection/secret) 21) ((resolve 'second) [1 2]) (some? (resolve 'map)))
  (println (some? (find-ns 'b.namespaces-reflection)) (find-ns 'nope.ns) (some? (find-ns 'clojure.core)))
  (println (ns-name (find-ns 'b.namespaces-reflection)) (symbol? (ns-name *ns*))))
(-main)
