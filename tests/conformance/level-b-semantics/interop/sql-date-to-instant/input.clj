(ns conformance.sql-date-to-instant
  (:import (java.time ZoneId)))

;; clojure.data.json's default java.sql.Date converter: the start of the
;; date's day in the default zone, here UTC, as an Instant.
(defn- sql-date->instant [^java.sql.Date d]
  (.toInstant (.atStartOfDay (.toLocalDate d) (ZoneId/systemDefault))))

(def day (java.sql.Date. 90061001))
(println (inst? day) (inst-ms day) (.getTime day) (instance? java.util.Date day))
(println (str (sql-date->instant day))
         (try (.toInstant day) (catch UnsupportedOperationException e [(class e) (ex-message e)])))
(println (str (sql-date->instant (java.sql.Date. -1))))

(defprotocol Describe (describe [x]))
(extend java.sql.Date Describe {:describe (fn [d] [:sql (inst-ms d)])})
(extend java.util.Date Describe {:describe (fn [d] [:util (inst-ms d)])})
(println (describe day) (describe #inst "1970-01-01T00:00:01Z"))
