(ns c.clojure-string-triml)
(defn -main [] (println (str "[" (clojure.string/triml " \ta ") "]") (str "[" (clojure.string/triml "") "]")))
(-main)
