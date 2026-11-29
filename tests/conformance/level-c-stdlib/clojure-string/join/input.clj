(ns c.clojure-string-join)
(defn -main [] (println (clojure.string/join "," ["a" "b"]) (clojure.string/join [1 nil 2]) (clojure.string/join "-" [])))
(-main)
