(ns conformance.fipp-instant-members
  (:import (java.sql Timestamp)
           (java.time ZoneId)
           (java.time.format DateTimeFormatter)))

;; The members fipp.ednize and fipp.ednize.instant use: extend-protocol of
;; Timestamp and java.lang.Class, instance? of IPending with .isRealized, and
;; the java.time formatting of an instant in GMT (#1351).
(def date-pattern (DateTimeFormatter/ofPattern "yyyy-MM-dd'T'HH:mm:ss.SSS-00:00"))

(defprotocol IEdn (-edn [x]))
(extend-protocol IEdn
  Timestamp
  (-edn [x]
    (let [dt (-> x .toInstant (.atZone (ZoneId/of "GMT")))]
      [:timestamp (.format dt DateTimeFormatter/ISO_LOCAL_DATE_TIME)]))
  java.util.Date
  (-edn [x]
    (let [dt (-> x .toInstant (.atZone (ZoneId/of "GMT")))]
      [:date (.format dt date-pattern)]))
  java.lang.Class
  (-edn [x] [:class x])
  Object
  (-edn [x] [:object x]))

(println (-edn (Timestamp. 86400123)) (-edn (Timestamp. 0)) (-edn #inst "2024-03-04T05:06:07.089Z"))
(println (-edn 1) (-edn :k) (-edn 'sym))

(defn pending? [x]
  (and (instance? clojure.lang.IPending x) (not (.isRealized ^clojure.lang.IPending x))))
(let [d (delay 1) l (lazy-seq [1])]
  (println (pending? d) (pending? l) (pending? 1) (pending? [1]))
  @d (doall l)
  (println (pending? d) (pending? l)))

;; ISO_LOCAL_DATE_TIME drops trailing fraction zeros; a pattern's S is the
;; leading digits of the fraction of a second.
(defn zoned [ms] (.atZone (java.time.Instant/ofEpochMilli ms) (ZoneId/of "UTC")))
(doseq [ms [0 100 120 999 -1 253402300800000 1700000000123]]
  (println (.format (zoned ms) DateTimeFormatter/ISO_LOCAL_DATE_TIME)
           (.format (zoned ms) (DateTimeFormatter/ofPattern "yy/M/d H:m:s S SS SSSS"))
           (.format DateTimeFormatter/ISO_INSTANT (zoned ms))
           (.format DateTimeFormatter/ISO_LOCAL_DATE_TIME (zoned ms))))
(println (str (.toInstant (zoned 5))))
