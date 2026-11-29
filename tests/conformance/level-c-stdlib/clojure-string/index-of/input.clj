(ns c.clojure-string-index-of)
(defn -main [] (println (clojure.string/index-of "a/b/c" "/") (clojure.string/index-of "a/b/c" "/" 2) (clojure.string/index-of "a/b/c" \c) (clojure.string/index-of "abc" "z")))
(-main)
