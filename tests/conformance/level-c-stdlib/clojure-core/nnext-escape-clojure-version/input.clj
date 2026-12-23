;; nnext, clojure.string/escape and *clojure-version*, which medley, data.csv
;; and tools.reader use (#1128).
(ns main
  (:require [clojure.string :as str]))

(prn (nnext [1 2 3]) (nnext [1 2]) (nnext nil) (nnext '(a b c d)))
(prn (str/escape "a\"b<c>" {\" "\\\"" \< "&lt;" \> "&gt;"}))
(prn (str/escape "abc" (fn [c] (when (= c \b) "B"))))
(prn (str/escape "" {\a "x"}) (str/escape "xyz" {}))
(prn (:major *clojure-version*) (:minor *clojure-version*) (:incremental *clojure-version*)
     (:qualifier *clojure-version*))
(prn (clojure-version))
