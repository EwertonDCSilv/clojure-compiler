(ns app.readers)

(defn- reversed [v] (vec (reverse v)))

(defn read-id
  "Reads #app/id [..] as the quoted vector in reverse order."
  [v]
  (list 'quote (reversed v)))

(defn read-pair
  "Reads #app/pair x as the code that builds [x x]."
  [x]
  [x x])
