(ns conformance.print-writer
  (:import (java.io PrintWriter StringWriter)))

;; A PrintWriter over a StringWriter: append, print (nil prints null), println
;; and flush, as clojure.data.json's pprint writes through one.
(let [w (StringWriter.) p (PrintWriter. w)]
  (.append p "ab")
  (.print p 1)
  (.print p :k)
  (.print p (str nil))
  (.println p "z")
  (.println p)
  (.flush p)
  (prn (str w)))
