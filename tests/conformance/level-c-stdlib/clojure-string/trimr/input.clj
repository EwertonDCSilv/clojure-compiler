(ns c.clojure-string-trimr)
(defn -main [] (println (str "[" (clojure.string/trimr " a\t ") "]") (str "[" (clojure.string/trimr "x") "]")))
(-main)
