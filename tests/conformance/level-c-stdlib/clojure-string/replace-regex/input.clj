(ns c.clojure-string-replace-regex
  (:require [clojure.string :as str]))

;; clojure.string/replace and replace-first with a Pattern (ADR-0022, #372):
;; Java's replacement rules ($n, \x) for a string, literal results of a function.

(println (str/replace "a1b22c333" #"\d+" "#") (str/replace "abc" #"x" "y") (str/replace "" #"" "-"))
(println (str/replace "John Smith" #"(\w+) (\w+)" "$2, $1") (str/replace "a.b" #"\." "\\$"))
(println (str/replace "abc" #"b" "\\\\") (str/replace "ab" #"(a)(b)?" "[$2$1]") (str/replace "abc" #"" "-"))
(println (str/replace "a1b2" #"\d" (fn [d] (str d d))) (str/replace "k=v" #"(\w)=(\w)" (fn [[_ k v]] (str v "=" k))))
(println (str/replace "a$b" #"a" (fn [_] "$1\\")) (str/replace "x😀y" #"." "<$0>") (str/replace "aaa" #"a*" "X"))
(println (str/replace-first "a1b2c3" #"\d" "#") (str/replace-first "abc" #"x" "y") (str/replace-first "a1b2" #"(\w)(\d)" "$2$1"))
(println (str/replace-first "a1b2" #"\d" (fn [d] (str "<" d ">"))) (str/replace-first "aaa" #"a*?" "-"))
(println (str/replace "a1" #"(\d)" "$12") (str/replace "abc" #"(b)" "$0$0"))
(println (try (str/replace "a" #"a" "$") (catch IllegalArgumentException _ :missing-group-index))
         (try (str/replace "a" #"a" "\\") (catch IllegalArgumentException _ :missing-escape))
         (try (str/replace "a" #"a" "$x") (catch IllegalArgumentException _ :illegal-group-reference))
         (try (str/replace "a" #"a" "$2") (catch IndexOutOfBoundsException _ :no-group)))
