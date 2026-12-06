(ns io.clojure_core.with_out_str.error)
(defn -main []
(try
(do (with-out-str (throw (ex-info "boom" {}))) (println :unexpected))
(catch Exception error
(println (:kind (ex-data error))))))
(-main)
