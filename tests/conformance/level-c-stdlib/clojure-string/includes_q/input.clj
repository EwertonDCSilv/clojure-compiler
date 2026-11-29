(ns c.clojure-string-includes)
(defn -main [] (println (clojure.string/includes? "routing" "ut") (clojure.string/includes? "routing" "x") (clojure.string/includes? "" "")))
(-main)
