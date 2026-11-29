(ns c.clojure-string-replace)
(defn -main [] (println (clojure.string/replace "aba" "a" "x") (clojure.string/replace "aaa" "aa" "b") (clojure.string/replace "abc" \b \x)))
(-main)
