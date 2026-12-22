(ns system-exit)

;; System/exit ends the process with its status; neither `finally` nor the
;; code after the call runs.
(println "before exit")
(try
  (System/exit 3)
  (finally (println "finally must not run")))
(println "after exit must not run")
