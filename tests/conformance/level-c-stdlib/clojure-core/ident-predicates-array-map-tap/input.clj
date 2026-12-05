(ns c.ident-predicates-array-map-tap)
(defn -main []
  (println (qualified-symbol? 'a/b) (qualified-symbol? 'b) (qualified-symbol? :a/b) (qualified-symbol? nil))
  (println (simple-symbol? 'b) (simple-symbol? 'a/b) (qualified-keyword? :a/b) (qualified-keyword? :b) (qualified-keyword? 'a/b))
  (println (ident? :a) (ident? 'a) (ident? "a") (simple-ident? :a) (simple-ident? 'a/b) (qualified-ident? :a/b) (qualified-ident? 'a))
  (println (array-map) (array-map :a 1) (array-map :a 1 :b 2) (get (array-map :a 1 :a 2) :a))
  (println (tap> {:event 1}) (tap> nil)))
(-main)
