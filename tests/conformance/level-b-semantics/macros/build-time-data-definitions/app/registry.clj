(ns app.registry)

(def table {:k 1})

(defonce registry (atom {:parsers #{:base}}))

(defn register! [k] (swap! registry update :parsers conj k) k)

(defn helper [] 2)
