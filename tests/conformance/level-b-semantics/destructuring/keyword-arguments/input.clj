(ns b.destructuring.keyword-arguments)
(defn configure [port & {:keys [host] :or {host "localhost"}}] [port host])
(defn -main [] (println (configure 8080) (configure 8080 :host "0.0.0.0")))
(-main)
