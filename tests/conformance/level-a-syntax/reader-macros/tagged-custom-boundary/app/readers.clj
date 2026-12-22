(ns app.readers)

(defn read-id [v] v)

(defn read-inc
  "Reads #app/inc n as the code (inc n), so nested tags compose."
  [n]
  (list 'inc n))
