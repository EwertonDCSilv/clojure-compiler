(ns c.clojure-core.regex-literals)

;; Regex literals compiled as java.util.regex.Pattern values (ADR-0022, #371),
;; read through re-matches and re-find. Shapes from clj-commons.format.exceptions,
;; clj-commons.ansi and io.pedestal.http.route.path.

(println (re-matches #"a+b" "aaab") (re-matches #"a+b" "aaabc") (re-matches #"(\d+)-(\d+)" "12-345"))
(println (re-find #"\d+" "abc 123 def 45") (re-find #"(a)|(b)" "b") (re-find #"z" "abc"))
(println (re-find #"a|ab" "ab") (re-find #"(a|ab)(c|bcd)" "abcd"))
(println (re-matches #"." "😀") (re-matches #".." "😀") (re-matches #"é+" "éé"))
(println (re-find #"x$" "x\n") (re-find #"x$" "x\n\n") (re-find #"x\z" "x\n") (re-find #"x\Z" "x\n"))
(println (re-matches #"(?i)hello" "HeLLo") (re-matches #"(?i)é" "É") (re-matches #"(?i:a)b" "Ab")
         (re-matches #"(?i:a)b" "AB"))
(println (re-matches #"(?s)a.b" "a\nb") (re-matches #"a.b" "a\nb") (re-matches #"a.b" "a\rb"))
(println (re-find #"(?m)^b$" "a\nb\nc") (re-find #"^b" "a\nb"))
(println (re-matches #"(?x) a  b # a comment" "ab") (re-matches #"(?x)[ a]+" "aa")
         (re-matches #"(?x)\Q a\E" " a"))
(println (re-matches #"\Qa.b\E" "a.b") (re-matches #"\Qa.b\E" "axb"))
(println (re-matches #"a{2,3}" "aaa") (re-matches #"a{2}" "aaa") (re-find #"a{2,}?" "aaaa")
         (re-find #"a{2,3}?" "aaa"))
(println (re-find #"\bfoo\b" "a foo b") (re-find #"\bfoo\b" "afoo") (re-find #"\Bfoo" "afoo"))
(println (re-matches #"[^abc]+" "xyz") (re-matches #"[\w.]+" "a.b_c") (re-matches #"[a-c]+[-x]" "cab-")
         (re-find #"\s+" "a \t b") (re-matches #"\D\W\S" "x!y"))
(println (re-find #"(?:ab)+" "ababx") (re-matches #"a*?" "") (re-find #"a*" "baa")
         (re-find #"(a*)*b" "aaab"))
(println (re-matches #"\x41é\t\\\." "Aé\t\\."))
(println (re-matches #"(?:([^:]+)://)?([^/]+)?(?:/([^\?]*)(?:\?(.*))?)?" "http://h.com/p/q?x=1")
         (re-matches #"^:(.+)$" ":id") (re-matches #"__\d+" "__42"))
(println (re-matches #"\Qclojure.lang.AFn.applyTo\E(Helper)?.*" "clojure.lang.AFn.applyToHelper"))

(defn literal [] #"y")
(let [p #"x"]
  (println (identical? p p) (identical? (literal) (literal)) (= #"x" #"x")
           (str p) (pr-str p) (instance? java.util.regex.Pattern p)))
(println #"a\.b" [#"q"])
