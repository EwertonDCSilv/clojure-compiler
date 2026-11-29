(ns c.clojure-string
  (:require [clojure.string :as str]))
(defn -main []
  (println (str/join ["a" "b" "c"]) (str/join ", " [1 :b "c" nil]) (str/join "-" []) (str/join "/" (list "x")))
  (println (str/starts-with? "pedestal" "ped") (str/starts-with? "ped" "pedestal") (str/starts-with? "abc" ""))
  (println (str/ends-with? "pedestal" "stal") (str/ends-with? "a" "ba") (str/ends-with? "abc" ""))
  (println (str/includes? "routing" "ut") (str/includes? "routing" "x") (str/includes? "" ""))
  (println (str/index-of "a/b/c" "/") (str/index-of "a/b/c" "/" 2) (str/index-of "a/b/c" \c) (str/index-of "abc" "z") (str/index-of "abc" "" 1))
  (println (str/blank? nil) (str/blank? "") (str/blank? " \t\n") (str/blank? " x "))
  (println (str/replace "a-b-c" "-" "+") (str/replace "aaa" "aa" "b") (str/replace "abc" \b \x) (str/replace "abc" "z" "y") (str/replace "" "" "x"))
  (println (str/lower-case "HeLLo-123") (str/upper-case "path/to") (str/upper-case ""))
  (println (str "[" (str/trim "  a b \n") "]") (str "[" (str/triml " \ta ") "]") (str "[" (str/trimr " a\t ") "]") (str "[" (str/trim "") "]"))
  (println (str/join "," (map str/upper-case ["get" "post"]))))
(-main)
