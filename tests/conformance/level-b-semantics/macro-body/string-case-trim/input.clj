(ns b.macro-body.string-case-trim
  (:require [clojure.string :as str]))
(prn (str/upper-case "abc") (str/trim "  x  "))
