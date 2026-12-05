(ns e.java-string-members
  (:require [clojure.string :as str]))

(defn pad-left [s width]
  (if (< (.length s) width) (str (apply str (map (fn [_] " ") (range (- width (.length s))))) s) s))

(defn -main []
  (let [s "héllo😀"]
    (println (.length s) (.length "") (.charAt s 1) (int (.charAt s 5)) (. s length))
    (println (.substring s 1) (.substring s 0 2) (.substring s 5 7) (. s (substring 2 4)))
    (println (.indexOf s "l") (.indexOf s "l" 3) (.indexOf s "z") (.indexOf s "😀") (.indexOf s "l" 4) (.indexOf s "" 9))
    (println (.. s (substring 1) (substring 1) length) (.length (.substring s 3)))
    (println (str/last-index-of "abc" "") (str/index-of "abc" "" 9) (str/last-index-of "abab" "b"))
    (println (pad-left "ab" 5) (pad-left "abcdef" 3) (map (fn [x] (.length x)) ["a" "bb" ""]))))
(-main)
