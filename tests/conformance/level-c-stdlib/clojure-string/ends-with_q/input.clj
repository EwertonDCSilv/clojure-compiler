(ns c.clojure-string-ends-with)
(defn -main [] (println (clojure.string/ends-with? "pedestal" "stal") (clojure.string/ends-with? "a" "ba") (clojure.string/ends-with? "abc" "")))
(-main)
