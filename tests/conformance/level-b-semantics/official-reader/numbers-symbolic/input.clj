(ns official-reader.numbers-symbolic)

(println (= Double/POSITIVE_INFINITY ##Inf))
(println (= Double/NEGATIVE_INFINITY ##-Inf))
(println (and (instance? Double ##NaN) (.isNaN ##NaN)))
