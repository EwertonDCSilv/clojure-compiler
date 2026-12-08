(ns e.promise-deliver)
(defn -main []
  (let [p (promise)]
    (future (deliver p 42))
    (println @p (realized? p))))
(-main)
(shutdown-agents)
