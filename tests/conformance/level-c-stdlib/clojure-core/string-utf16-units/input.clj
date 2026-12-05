(ns c.string-utf16-units
  (:require [clojure.string :as str]))

(defn -main []
  (let [s "a😀b"]
    (println (count s) (count "😀") (count (seq s)) (= s (apply str (seq s))))
    (println (subs s 0 1) (subs s 1 3) (subs s 3) (str/index-of s "b") (str/index-of s "😀")
             (str/last-index-of "😀😀" "😀") (str/index-of s "b" 2))
    (println (int (nth s 1)) (int (nth s 2)) (int (get s 3)) (= (str (nth s 1) (nth s 2)) "😀"))
    (println (subs s 0 2) (count (subs s 0 2)) (subs s 2) (= "😀" (str (subs s 1 2) (subs s 2 3))))
    (let [[a b c d] s] (println a d (int b) (int c)))
    (println (vec (map int "😀")) (apply str (reverse "ab😀")) (str/includes? s "😀"))
    (println (count "λé") (subs "λéx" 1) (str/index-of "λéx" "x"))))
(-main)
