(def ^:dynamic *d* 1)
(defn read-d [] *d*)
(prn (binding [*d* 2] (read-d)) (read-d))
