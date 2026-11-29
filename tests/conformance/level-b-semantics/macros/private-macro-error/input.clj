(ns b.macros.private-macro-error (:require [lib.macros :as m]))
(defn -main [] (println (m/secret)))
(-main)
