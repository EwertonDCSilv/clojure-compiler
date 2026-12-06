(ns e.java-interop.string-search-char-map
  (:require [clojure.set :as set]))

;; Shapes from clj-commons.format.exceptions: the inverted Compiler/CHAR_MAP that
;; demangles Java class names, String.regionMatches while scanning, and
;; String.lastIndexOf on file names.

(def clojure->java
  (->> Compiler/CHAR_MAP
       set/map-invert
       (sort-by #(-> % first count))
       reverse))

(defn- match-mangled [^String s i]
  (->> clojure->java
       (filter (fn [[k _]] (.regionMatches s i k 0 (count k))))
       first))

(defn demangle [^String s]
  (let [n (.length s)
        result (StringBuilder. n)]
    (loop [i 0]
      (cond
        (>= i n) (.toString result)
        (= \_ (.charAt s i)) (let [[match replacement] (match-mangled s i)]
                               (.append result replacement)
                               (recur (long (+ i (count match)))))
        :else (do
                (.append result (.charAt s i))
                (recur (inc i)))))))

(println (count Compiler/CHAR_MAP) (get Compiler/CHAR_MAP \?) (get Compiler/CHAR_MAP \-)
         (get clojure.lang.Compiler/CHAR_MAP \*))
(println (sort (vals Compiler/CHAR_MAP)))
(println (mapv demangle ["valid_QMARK_" "swap_BANG_" "a_b_GT_c" "x_STAR__PLUS_"]))
(println (.lastIndexOf "core.clj" ".") (.lastIndexOf "abcb" "b") (.lastIndexOf "abcb" "b" 2)
         (.lastIndexOf "abcb" "b" -1) (.lastIndexOf "abcb" "b" 99) (.lastIndexOf "abc" "")
         (.lastIndexOf "abc" "" 1) (.lastIndexOf "a😀b😀" "😀") (.lastIndexOf "abc" "z"))
(println (.regionMatches "a_QMARK_b" 1 "_QMARK_" 0 7) (.regionMatches "abc" -1 "a" 0 1)
         (.regionMatches "abc" 0 "a" 0 -1) (.regionMatches "abc" 2 "cd" 0 2)
         (.regionMatches "abc" 1 "xbc" 1 2) (.regionMatches "abc" 0 "abcd" 0 4))
