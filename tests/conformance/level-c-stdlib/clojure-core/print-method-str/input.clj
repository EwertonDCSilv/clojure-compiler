(ns c.print-method-str
  (:import (java.io Writer)))

;; str of a value at the top level calls toString, never print-method, so a
;; print-method that calls str on its own value does not recurse, as
;; tools.reader's UUID print-method does (#931); pr, print and nested values
;; still reach print-method.

(defrecord Point [x y])

(defmethod print-method Point [p ^Writer w]
  (.write w (str "#point[" (:x p) " " (:y p) "]")))

(defmethod print-method java.util.UUID [uuid ^Writer w]
  (.write w (str "#uuid \"" (str uuid) "\"")))

(defmethod print-method java.util.Date [d ^Writer w]
  (.write w (str "#date \"" (str d) "\"")))

(def uuid #uuid "00000001-0002-0003-0004-000000000005")
(def date #inst "2020-01-02T03:04:05.006Z")

(prn (str uuid) (pr-str uuid) (str [uuid]) (str "id=" uuid))
(prn uuid)
(println uuid [uuid])
(prn (str date) (pr-str date) (str {:d date}))
(prn (pr-str (->Point 1 2)) (str [(->Point 1 2)]) (str (list (->Point 3 4))))
(print (->Point 5 6) "|" uuid)
(newline)
