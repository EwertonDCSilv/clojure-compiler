(ns c.clojure-core.read-string-forms
  (:require [clojure.edn :as edn]))

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(defn read-or-error [read s]
  (try (read s) (catch Exception _ :error)))

(println "symbols")
(doseq [s ["x" "a/b" "/" "clojure.core//" "a'b" "a#b" "a/1" "nil" "true"]]
  (let [v (read-string s)]
    (show s v (symbol? v))))
(doseq [s ["a:" "a::b" "/a" "a/" "ns:/a"]]
  (show s (read-or-error read-string s)))

(println "lists")
(show (read-string "(a b)") (list? (read-string "(a b)")))
(show (read-string "(defn f [x] (inc x))"))
(show (= '(a [b] {:c d}) (read-string "(a [b] {:c d})")))

(println "reader macros")
(doseq [s ["'x" "'  x" "@x" "@  x" "~x" "~  x" "~@x" "~@  x" "~ @x"
           "#'x" "#'\nx" "''x" "'(a [b] {:c d})" "[x 'y]"
           "#'clojure.core/inc"]]
  (show s (read-string s)))
(show (= '(quote x) (read-string "'x")))
(show (= '(clojure.core/deref x) (read-string "@x")))

(println "token ends")
(doseq [s ["x@y" "a~b" "a^b" "a`b"]]
  (show s (read-string s)))

(println "regex")
(let [re (read-string "#\"\\d+\"")]
  (show (str re) (re-find re "ab12")))
(show (str (read-string "#\"a\\\"b\"")))
(show (re-matches (read-string "#\"a.c\"") "abc"))

(println "edn")
(doseq [s ["x" "a/b" "(a b)" "'x" "a'b"]]
  (show s (edn/read-string s)))
(doseq [s ["@x" "~x" "#'x" "x@y" "#\"a\""]]
  (show s (read-or-error edn/read-string s)))
