(ns c.clojure-string-trim)
(defn -main [] (println (str "[" (clojure.string/trim " a ") "]") (str "[" (clojure.string/trim "\t\n") "]") (str "[" (clojure.string/trim "x") "]")))
(-main)
