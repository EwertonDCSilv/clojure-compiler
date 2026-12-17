(ns simple-date-format
  (:import [java.text SimpleDateFormat]
           [java.util TimeZone]
           [java.sql Timestamp]))

;; SimpleDateFormat with the letters and quoting of tools.reader's
;; default_data_readers.clj patterns (#898).

(defn formatter [pattern zone]
  (doto (SimpleDateFormat. pattern)
    (.setTimeZone (TimeZone/getTimeZone zone))))

(def instants
  [#inst "2024-02-29T06:30:00.005Z"
   #inst "0001-01-01T00:00:00Z"
   #inst "1582-10-04T23:59:59.999Z"
   #inst "1969-12-31T23:59:59.999Z"
   (Timestamp. 1234567)])

(def patterns
  [["yyyy-MM-dd'T'HH:mm:ss.SSS-00:00" "GMT"]
   ["yyyy-MM-dd'T'HH:mm:ss" "GMT"]
   ["y/M/d H:m:s.S yy ''+'' 'it''s'" "GMT+05:30"]
   ["yyyyy yyy SS SSSS" "GMT-10:00"]
   ["''" "GMT"]
   ["'a''b'" "GMT"]
   ["" "GMT"]])

(doseq [[pattern zone] patterns]
  (let [f (formatter pattern zone)]
    (prn pattern (mapv #(.format f %) instants))))

(doseq [pattern ["yyyy-qq" "yyyy 'T" "HH:mm:ss.SSSx"]]
  (prn pattern
       (try (SimpleDateFormat. pattern)
            :built
            (catch IllegalArgumentException e (.getMessage e)))))
