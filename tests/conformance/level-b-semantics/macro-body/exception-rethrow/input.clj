(prn (try
       (try (throw (ex-info "in" {}))
            (catch Exception e (throw (ex-info "out" {:cause (ex-message e)}))))
       (catch Exception e (ex-data e))))
