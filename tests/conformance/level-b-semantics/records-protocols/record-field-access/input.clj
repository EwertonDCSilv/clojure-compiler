(ns app.main)

(defrecord ErrorContainer [error])

(def e (->ErrorContainer {:bad 1}))

(defn error-val [x]
  (.-error ^ErrorContainer x))

(println (error-val e))
(println (.-error e) (. e -error) (. e error) (.error e))
(println (map #(.-error %) [(->ErrorContainer 1) (map->ErrorContainer {:error 2})]))
