(ns user
  (:import (java.util Date Calendar GregorianCalendar TimeZone)
           (java.sql Timestamp)))

;; The date classes are class values: class, instance?, = and printing.
(def d #inst "2020-01-02T03:04:05.006-00:00")
(prn (class d) (= Date (class d)) (= java.util.Date (class d)))
(prn (instance? Date d) (instance? java.util.Date d) (instance? Calendar d)
     (instance? Timestamp d) (instance? TimeZone d) (instance? Date 1))
(prn [Date Calendar GregorianCalendar TimeZone Timestamp java.sql.Timestamp])
;; Date.getTime returns the milliseconds since the epoch.
(prn (.getTime d) (= (.getTime d) (inst-ms d)) (.getTime #inst "1969-12-31T23:59:59.999-00:00"))
;; Multimethods dispatch on the classes.
(defmulti kind class)
(defmethod kind Date [_] :date)
(defmethod kind java.util.Calendar [_] :calendar)
(defmethod kind :default [_] :other)
(prn (kind d) (kind 1))
;; print-method methods for the classes take effect; print-dup dispatches on them too.
(defmethod print-method java.util.Date [x w] (.write w (str "#date " (.getTime x))))
(defmethod print-dup java.sql.Timestamp [x w] (.write w "#ts"))
(prn d [d])
