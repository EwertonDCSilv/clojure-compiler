(ns c.string-sequences
  (:require [clojure.string :as str]))

(defn wild? [s] (contains? #{\: \*} (first s)))

(defn -main []
  (println (count "abc") (count "λé") (count "") (nth "abc" 1) (nth "abc" 5 :x) (nth "λé" 1))
  (println (first "λé") (first "") (rest "abc") (rest "") (seq "ab") (seq "") (next "a"))
  (let [[a b & r] "xyz"] (println a b r))
  (println (get "abc" 1) (get "abc" 9) (get "abc" 9 :nf))
  (println (apply str (reverse "héllo")) (count (filter (fn [c] (= c \l)) "hello")) (map identity "ab"))
  (println (subs "λéx" 1) (subs "λéx" 1 2) (str/index-of "λéx" "x") (str/last-index-of "aλa" "a")
           (str/index-of "λéx" "é" 1) (str/index-of "λéx" "λ" 1))
  (println (butlast "ab") (partition-by identity "aabbbc") (wild? ":id") (wild? "a") (empty? "") (empty? "a"))
  (println (= \a (first "a")) (str (first "λ")) (= \b (nth "abc" 1)) (vec "ab"))
  (println (str/split-lines "λ\nb") (str/trim "  λ  ") (count (str/trim " λé "))))
(-main)
