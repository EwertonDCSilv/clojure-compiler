(ns c.boolean-simple-keyword-q)
(defn -main []
  (println (boolean nil) (boolean false) (boolean 0) (boolean "") (boolean :a))
  (println (boolean? true) (boolean? false) (boolean? nil) (boolean? 1) (boolean? "true"))
  (println (simple-keyword? :a) (simple-keyword? :ns/a) (simple-keyword? 'a) (simple-keyword? nil) (simple-keyword? "a")))
(-main)
