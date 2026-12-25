(ns conformance.date-to-instant
  (:import (java.time Instant)
           (java.time.format DateTimeFormatter)))

;; java.util.Date.toInstant and DateTimeFormatter/ISO_INSTANT, as
;; clojure.data.json writes dates: whole seconds print no fraction, other
;; instants their milliseconds.
(let [d #inst "2024-01-02T03:04:05.678-00:00"
      i (.toInstant d)
      f DateTimeFormatter/ISO_INSTANT]
  (println (.format f i) (str i) (.toEpochMilli i) (inst-ms i) (inst? i) (instance? Instant i))
  (println (.format f (.toInstant #inst "1970-01-01T00:00:00Z"))
           (.format f (Instant/ofEpochMilli 100))
           (.format f (Instant/ofEpochMilli -1))
           (.format f (Instant/ofEpochMilli 253402300800000))
           (.format f (Instant/ofEpochMilli -62167219200001)))
  (println (pr-str [(.format f (.toInstant #inst "1582-10-04T12:00:00Z"))])))
