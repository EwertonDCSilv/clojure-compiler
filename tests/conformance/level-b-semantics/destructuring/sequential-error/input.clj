(ns b.destructuring.sequential-error)
(defn -main [] (let [[a :as v b] [1 2]] [a v b]))
(-main)
