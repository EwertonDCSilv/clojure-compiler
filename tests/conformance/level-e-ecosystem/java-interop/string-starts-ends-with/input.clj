;; Shape of io.pedestal.http.route/url-for: a path gets a leading "/" unless it
;; already starts with one.
(defn leading-slash [path]
  (str (when-not (.startsWith path "/") "/") path))

(println (leading-slash "users") (leading-slash "/users") (leading-slash ""))
(println (.startsWith "abc" "") (.startsWith "abc" "ab") (.startsWith "abc" "abcd")
         (.startsWith "abc" "b"))
(println (.startsWith "abc" "bc" 1) (.startsWith "abc" "" 3) (.startsWith "abc" "" 4)
         (.startsWith "abc" "a" -1) (.startsWith "abc" "c" 2))
(println (.endsWith "abc" "bc") (.endsWith "abc" "") (.endsWith "abc" "abc")
         (.endsWith "abc" "xabc") (.endsWith "abc" "b"))
;; UTF-16 units: the emoji is a surrogate pair, so a lone high surrogate prefix
;; matches its first unit, as on the JVM.
(def s "ação 😀!")
(println (.startsWith s "aç") (.endsWith s "😀!") (.startsWith s "😀" 5)
         (.startsWith s (subs "😀" 0 1) 5) (.endsWith s "ão"))
