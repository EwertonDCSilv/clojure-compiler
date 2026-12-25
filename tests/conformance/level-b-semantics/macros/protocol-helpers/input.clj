;; Macros call, while they expand, helpers that dispatch through a protocol
;; extended with extend-protocol and extend-type or implemented by reify, and
;; pass a resolved helper of that namespace back to it (#1224).

(ns macros.protocol-helpers
  (:require [lib.conv :refer [defconversion split-on with-reified satisfied]]))

(defconversion kebab "kebab Case_label" clojure.string/lower-case clojure.string/lower-case "-")
(defconversion pascal "pascal case_label" clojure.string/capitalize clojure.string/capitalize "")
(defconversion shout "shoutIt now" lib.sep/shout lib.sep/shout "_")

(println kebab)
(println pascal)
(println shout)
(println (split-on "," "a,b,c"))
(println (split-on #"[0-9]" "a1b2c"))
(println (split-on :- "x-y"))
(println (with-reified "abcdef"))
(println (satisfied))
