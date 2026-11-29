(ns app.main
  (:require [lib.macros :as m :refer [unless]]
            [lib.more :refer :all]))
(defn -main []
  (println (m/twice 21) (lib.macros/twice 2))
  (unless false (println :unless))
  (println (m/tagged 3) (m/quad 1) (m/call-helper 7) (triple 5)))
(-main)
