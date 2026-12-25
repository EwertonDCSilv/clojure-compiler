(ns conformance.rt-check-spec-asserts)

;; clojure.spec.alpha's check-asserts? reads the static field
;; RT/checkSpecAsserts, and check-asserts changes it with set! (#1353).
(defn check-asserts? [] clojure.lang.RT/checkSpecAsserts)
(defn check-asserts [flag] (set! (. clojure.lang.RT checkSpecAsserts) flag))
(println (check-asserts?) (check-asserts true) (check-asserts?))
(println (set! clojure.lang.RT/checkSpecAsserts false) (check-asserts?))
