(ns b.destructuring-keyword-arguments-coercion)

(defn configure [name & {:keys [port host] :or {port 80}}]
  [name host port])

(defn opts [& {:as all}] all)

(defn -main []
  (println (configure "svc" :host "h" :port 8080) (configure "svc") (configure "svc" :host "x"))
  (println (configure "svc" {:host "m" :port 1}) (opts) (opts :a 1))
  (let [{:keys [a]} (list :a 5)] (println a))
  (let [{:keys [b]} '({:b 7})] (println b)))
(-main)
