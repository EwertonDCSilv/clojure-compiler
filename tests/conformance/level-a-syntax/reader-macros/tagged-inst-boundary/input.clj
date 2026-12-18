(ns reader-macros.tagged-inst-boundary)

(doseq [t [#inst "2026"
           #inst "2026-02"
           #inst "2026-02-03T04"
           #inst "2026-02-03T04:05:06.1"
           #inst "2026-02-03T04:05:06.123456789123"
           #inst "2026Z"
           #inst "2026-01+01:30"
           #inst "2026-01-01T00:00:00-23:59"
           #inst "2024-02-29"
           #inst "2026-12-31T23:59:60Z"
           #inst "1969-12-31T23:59:59.999Z"
           #inst "1582-10-15"
           #inst "1582-10-04"
           #inst "1582-10-10"
           #inst "1500-02-28"
           #inst "0001-01-01"
           #inst "9999-12-31T23:59:59.999+00:00"]]
  (println (pr-str t) (inst-ms t)))
(prn # inst ,"1970")
