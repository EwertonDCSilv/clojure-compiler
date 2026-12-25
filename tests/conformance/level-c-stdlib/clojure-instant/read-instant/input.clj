;; clojure.instant parses RFC3339-like timestamps into Dates, Calendars and
;; Timestamps, and a require inside a top-level `def` loads at build time, as
;; fipp.util/instant-supported? does it (#1354).
(ns c.clojure-instant.read-instant)

(def instant-supported?
  (and (try
         (Class/forName "java.sql.Timestamp")
         true
         (catch ClassNotFoundException _
           false))
       (try
         (require '[clojure.instant])
         true
         (catch ExceptionInInitializerError _
           false))))

(prn instant-supported?)

(def date (clojure.instant/read-instant-date "2020-03-04T05:06:07.891+02:30"))
(prn (instance? java.util.Date date) (.getTime date))
(prn (.getTime (clojure.instant/read-instant-date "1500-01-01")))

(def stamp (clojure.instant/read-instant-timestamp "1999-12-31T23:59:60.123456789Z"))
(prn (instance? java.sql.Timestamp stamp) (.getTime stamp) (.getNanos stamp))

(prn (.getTimeInMillis (clojure.instant/read-instant-calendar "2020-03-04T05:06:07-03:00")))
(prn (clojure.instant/parse-timestamp vector "2021-02"))
(prn (clojure.instant/parse-timestamp vector "2021-02-03T04:05:06.7-01:30"))

(defn failure [s]
  (try
    (clojure.instant/read-instant-date s)
    (catch RuntimeException e (.getMessage e))))

(prn (failure "2021-02-30"))
(prn (failure "2020-01-01T23:60"))
(prn (failure "nope"))
