(ns c.clojure-string-split-lines-last-index-of-capitalize
  (:require [clojure.string :as s]))
(defn -main []
  (println (s/split-lines "a\nb") (s/split-lines "a\r\nb\n") (count (s/split-lines "")) (s/split-lines "\n") (s/split-lines "a\n\nb\n\n") (s/split-lines "x"))
  (println (s/last-index-of "abcabc" "bc") (s/last-index-of "abcabc" "bc" 3) (s/last-index-of "abc" "") (s/last-index-of "abc" "z") (s/last-index-of "abca" \a))
  (println (s/capitalize "hELLO") (count (s/capitalize "")) (s/capitalize "a")))
(-main)
