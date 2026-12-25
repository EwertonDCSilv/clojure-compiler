(let [e (ex-info "outer" {} (ex-info "inner" {}))]
  (prn (ex-message (ex-cause e))))
