(ns app.main
  (:require [app.fmt :as f]))

(println f/config)
(println (:indent f/config) (:name f/config))
(print (f/resource-text "app/nested/notes.txt"))
(println (f/resource-found? "app/config.edn") (f/resource-found? "app/missing.edn"))
