(ns official-reader.strings-surrogates)

(defn code-units
  [s]
  (and (string? s) (map int s)))

(println (= [0xd800] (code-units "\ud800")))
(println (= [0xdfff] (code-units "\udfff")))
