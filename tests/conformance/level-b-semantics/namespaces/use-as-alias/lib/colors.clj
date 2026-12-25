(ns lib.colors)

(def primary [:red :green :blue])

(defn pick [i] (nth primary i))
