(ns b.macros.expansion-error)
(defmacro boom [] (nth [] 5))
(defn -main [] (println (boom)))
(-main)
