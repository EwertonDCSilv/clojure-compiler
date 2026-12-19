(ns official-reader.strings-empty)

(defn code-units
  [s]
  (and (string? s) (map int s)))

(println (= [] (code-units "")))
