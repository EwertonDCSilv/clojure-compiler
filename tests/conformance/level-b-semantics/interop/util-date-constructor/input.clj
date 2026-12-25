(ns conformance.util-date-constructor)

;; (java.util.Date. millis) builds the instant clojure.spec.gen.alpha's inst?
;; generator does, and (java.util.Date.) the current one; java.sql.Date keeps
;; its own constructor (#1352).
(def d (java.util.Date. 86400123))
(println d (inst-ms d) (.getTime d) (class d) (= d #inst "1970-01-02T00:00:00.123Z"))
(def now (java.util.Date.))
(println (inst? now) (< 1700000000000 (inst-ms now)) (class now))
(def sql (java.sql.Date. 86400123))
(println (class sql) (inst-ms sql) (instance? java.util.Date sql))
