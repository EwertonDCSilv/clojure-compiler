;; Throwable stack traces: getStackTrace and setStackTrace on native exceptions (#1230).
(ns user)

(def e (Exception. "x"))
(prn (.setStackTrace e (.getStackTrace (RuntimeException. "y"))) (.getMessage e))
(prn (try
       (throw (doto (ex-info "z" {:a 1}) (.setStackTrace (.getStackTrace (Throwable.)))))
       (catch clojure.lang.ExceptionInfo caught [(ex-message caught) (ex-data caught)])))
(defn rethrow-with-trace
  "Throws a copy of `t` that carries the stack trace of `source`."
  [t source]
  (throw (doto (RuntimeException. (.getMessage t) t)
           (.setStackTrace (.getStackTrace source)))))
(prn (try (rethrow-with-trace (IllegalStateException. "inner") (Exception. "site"))
          (catch RuntimeException caught
            [(.getMessage caught) (.getMessage (.getCause caught))])))
