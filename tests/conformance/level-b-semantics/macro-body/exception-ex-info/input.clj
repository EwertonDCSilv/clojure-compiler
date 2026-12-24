(prn (try (throw (ex-info "boom" {:k 1}))
       (catch clojure.lang.ExceptionInfo e [(ex-message e) (ex-data e)])))
