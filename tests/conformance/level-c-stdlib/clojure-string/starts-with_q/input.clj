(ns c.clojure-string-starts-with)
(defn -main [] (println (clojure.string/starts-with? "abc" "a") (clojure.string/starts-with? "a" "abc") (clojure.string/starts-with? "abc" "")))
(-main)
