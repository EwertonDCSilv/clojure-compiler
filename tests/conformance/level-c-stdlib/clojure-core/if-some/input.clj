(ns c.if-some)
(defn -main [] (println (if-some [x false] :some :none) (if-some [x nil] :some :none)))
(-main)
