(ns c.when-some)
(defn -main [] (println (when-some [x false] [:some x]) (when-some [x nil] :never)))
(-main)
