(ns c.juxt)
(defn -main [] (println ((juxt inc dec) 5) ((juxt first count) [9 8])))
(-main)
