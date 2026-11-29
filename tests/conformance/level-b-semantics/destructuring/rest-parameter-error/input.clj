(ns b.destructuring.rest-parameter-error)
(defn f [a & b c] [a b c])
(defn -main [] (println (f 1 2 3)))
(-main)
