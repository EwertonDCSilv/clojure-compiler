;; A file without an ns form defines its vars in user, apart from clojure.core (#982).
(defn regex-groups [a b c] [:groups a b c])
(defn unix-path-of [x] [:path x])
(def answer 42)

(prn (re-find #"a(b)" "xaby") (re-matches #"(\d+)-(\d+)" "12-34"))
(prn (regex-groups 1 2 3) (unix-path-of "/tmp") answer)
(prn (var regex-groups) (var answer) (str *ns*))
(prn (user/regex-groups :a :b :c) user/answer)
