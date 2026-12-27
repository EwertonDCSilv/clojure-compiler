(let [m (re-matcher #"(a+)(b)?" "zaab za")]
  (prn (instance? java.util.regex.Matcher m))
  (prn (re-find m) (re-groups m))
  (prn (re-find m) (re-groups m))
  (prn (re-find m) (re-find m)))
(let [m (re-matcher #"a*" "a")]
  (prn (re-find m) (re-find m) (re-find m)))
