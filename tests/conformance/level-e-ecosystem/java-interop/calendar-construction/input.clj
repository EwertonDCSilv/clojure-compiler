(ns calendar-construction
  (:import [java.util Calendar Date GregorianCalendar TimeZone]
           [java.sql Timestamp]))

;; GregorianCalendar, TimeZone and Timestamp as tools.reader's
;; default_data_readers.clj builds instants (#897).

(defn calendar [[y mo d h mi s ms zone]]
  (doto (GregorianCalendar. y mo d h mi s)
    (.set Calendar/MILLISECOND ms)
    (.setTimeZone (TimeZone/getTimeZone zone))))

(def cases
  [[2024 0 31 23 59 58 999 "GMT"]
   [2024 1 29 12 0 0 5 "GMT+05:30"]
   [1999 11 31 23 59 59 0 "GMT-03:00"]
   [1582 9 4 0 0 0 0 "GMT"]
   [1582 9 15 0 0 0 0 "GMT"]
   [1582 9 29 0 0 0 0 "GMT"]
   [1582 9 40 0 0 0 0 "GMT"]
   [1000 5 15 6 7 8 9 "GMT+14:00"]
   [1 0 1 0 0 0 0 "GMT"]
   [2024 12 1 24 0 61 1500 "GMT"]])

(doseq [fields cases]
  (let [c (calendar fields)]
    (prn (.getTimeInMillis c) (.getTime c) (instance? Calendar c))))

;; Once its instant is computed, a new zone keeps the instant.
(let [c (calendar [2024 0 1 0 0 0 0 "GMT"])]
  (prn (.getTimeInMillis c))
  (.setTimeZone c (TimeZone/getTimeZone "GMT+01:00"))
  (prn (.getTimeInMillis c))
  (.set c Calendar/MILLISECOND 250)
  (prn (.getTime c)))

(doseq [id ["GMT" "UTC" "GMT+01:00" "GMT-1" "GMT+0130" "GMT+123" "GMT+010"
            "GMT-23:59" "GMT+0" "GMT-00:00" "GMT+5:7" "GMT+24" "GMT+" "GMT+23:60"]]
  (let [zone (TimeZone/getTimeZone id)]
    (prn id (.getID zone) (.getRawOffset zone))))

(let [ts (Timestamp. 1234567)]
  (prn (.getTime ts) (.getNanos ts) (inst? ts) (instance? Date ts))
  (.setNanos ts 987654321)
  (prn (.getTime ts) (.getNanos ts) (inst-ms ts))
  (prn (try (.setNanos ts -1)
            (catch IllegalArgumentException e (.getMessage e)))))

(let [ts (Timestamp. -1)]
  (prn (.getTime ts) (.getNanos ts)))

(let [base (calendar [1970 0 1 0 0 1 0 "GMT+02:00"])
      ts (doto (Timestamp. (.getTimeInMillis base)) (.setNanos 5))]
  (prn (.getTime ts) (.getNanos ts)))
