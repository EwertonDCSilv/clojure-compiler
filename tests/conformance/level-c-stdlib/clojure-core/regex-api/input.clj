(ns c.clojure-core.regex-api
  (:import (java.util.regex Pattern PatternSyntaxException)))

;; re-pattern, re-seq and the java.util.regex.Pattern members of ADR-0022 (#372).
;; Shapes from io.pedestal.http.route.path and clj-commons.format.exceptions.

(def p (re-pattern "(\\d+)-(\\d+)"))
(println (re-matches p "12-34") (re-find (re-pattern "x+") "axxb") (identical? p (re-pattern p)))
(println (re-seq #"\d+" "a1b22c333") (re-seq #"(\w)(\d)" "a1b2") (re-seq #"z" "abc") (re-seq #"" "ab"))
(println (re-seq #"a*" "baaab") (re-seq #"." "x😀y") (seq? (re-seq #"a" "aa")))
(println (str (re-pattern "a.b")) (.pattern #"q+") (.pattern (Pattern/compile "[a-z]")) (instance? Pattern (Pattern/compile "x")))
(println (Pattern/quote "a.b") (Pattern/quote "x\\Ey") (re-matches (re-pattern (Pattern/quote "1+1=2")) "1+1=2"))
(println (re-find (re-pattern (str "^" (Pattern/quote "a.b") "$")) "a.b") (re-find (re-pattern (str (Pattern/quote "\\E") "z")) "\\Ez"))
(println (try (re-pattern "(a") (catch PatternSyntaxException _ :syntax))
         (try (re-pattern "a{2,1}") (catch IllegalArgumentException _ :illegal-argument)))
(let [ids (re-pattern ":([a-z]+)")]
  (println (map second (re-seq ids "/users/:id/posts/:post-id"))))
