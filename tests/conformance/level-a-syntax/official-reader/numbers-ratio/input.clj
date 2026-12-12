(ns official-reader.numbers-ratio)

(println (instance? clojure.lang.Ratio 1/2))
(println (instance? clojure.lang.Ratio -1/2))
(println (instance? clojure.lang.Ratio +1/2))
