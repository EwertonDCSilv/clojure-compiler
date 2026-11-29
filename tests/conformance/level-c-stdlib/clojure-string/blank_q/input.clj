(ns c.clojure-string-blank)
(defn -main [] (println (clojure.string/blank? nil) (clojure.string/blank? "") (clojure.string/blank? " \t\n") (clojure.string/blank? " x ")))
(-main)
