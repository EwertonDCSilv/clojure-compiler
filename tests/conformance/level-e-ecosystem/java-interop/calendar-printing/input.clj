(ns calendar-printing
  (:import [java.util Calendar GregorianCalendar TimeZone]
           [java.sql Timestamp]))

;; Printing calendars as tools.reader's default_data_readers.clj does:
;; format with indexed %t conversions and Writer.write(s, off, len) (#900).

(defn calendar [[y mo d h mi s ms zone]]
  (doto (GregorianCalendar. y mo d h mi s)
    (.set Calendar/MILLISECOND ms)
    (.setTimeZone (TimeZone/getTimeZone zone))))

(defn print-calendar
  "tools.reader's print-calendar."
  [^Calendar c, ^java.io.Writer w]
  (let [calstr (format "%1$tFT%1$tT.%1$tL%1$tz" c)
        offset-minutes (- (.length calstr) 2)]
    (.write w "#inst \"")
    (.write w calstr 0 offset-minutes)
    (.write w ":")
    (.write w calstr offset-minutes 2)
    (.write w "\"")))

(def calendars
  (mapv calendar
        [[2024 1 29 12 0 0 5 "GMT+05:30"]
         [1999 11 31 23 59 59 999 "GMT-03:00"]
         [1000 5 15 6 7 8 9 "GMT+14:00"]
         [1582 9 4 0 0 0 0 "GMT"]
         [-5 0 1 0 0 0 0 "GMT"]
         [2024 0 31 23 59 59 0 "GMT-00:00"]]))

(doseq [c calendars]
  (prn (with-out-str (print-calendar c *out*)) (pr-str c)))

(let [c (first calendars)]
  (prn (format "%1$tY|%1$tm|%1$td|%1$tH|%1$tM|%1$tS|%1$tL|%1$tz" c))
  (prn (format "%2$s %1$s %s %s" "a" "b"))
  (prn (format "GMT%s%02d:%02d" "-" 3 0)))

(let [ts (doto (Timestamp. 1234567) (.setNanos 5))]
  (prn (pr-str ts))
  (prn (format ".%09d-00:00" (.getNanos ts))))
