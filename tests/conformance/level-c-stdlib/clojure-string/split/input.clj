(ns c.clojure-string-split
  (:require [clojure.string :as str]))

;; clojure.string/split with a Pattern (ADR-0022, #372): Java's String.split
;; rules for trailing empty strings, zero-width matches and the limit.

(println (str/split "a,b,,c,," #","))
(println (str/split "a,b,,c,," #"," -1) (str/split "a,b,,c,," #"," 2) (str/split "a,b,c" #"," 1))
(println (str/split "" #",") (str/split "abc" #",") (str/split ",a" #",") (str/split "," #","))
(println (str/split "abc" #"") (str/split "abc" #"" 2) (str/split "a1b22c" #"\d*"))
(println (str/split "  a  b " #"\s+") (str/split "x😀y😀" #"😀") (str/split "aXbxc" #"(?i)x"))
(println (str/split "key=value=more" #"=" 2) (str/split "a.b.c" #"\.") (str/split "/a/b/" #"/"))
(println (count (str/split "a,b" #",")) (vector? (str/split "a,b" #",")))
(println (str/split "a1b2c3" #"(\d)") (str/split "aaa" #"a") (str/split "aaa" #"a" -1))
