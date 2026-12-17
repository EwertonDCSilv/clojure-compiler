(ns c.java-interop.double-statics)

(defn show [x & xs]
  (println (reduce (fn [acc y] (str acc " " (pr-str y))) (pr-str x) xs)))

(show (Double/isNaN ##NaN) (Double/isNaN 1.5) (Double/isNaN ##Inf) (Double/isNaN 0))
(show (Double/isInfinite ##Inf) (Double/isInfinite ##-Inf) (Double/isInfinite ##NaN)
      (Double/isInfinite 1.0E10) (Double/isInfinite 7))
(show (= Double/MAX_VALUE 1.7976931348623157E308) (float? Double/MAX_VALUE))
(show (Double/isInfinite (* 2 Double/MAX_VALUE)) (Double/isInfinite Double/MAX_VALUE))
(show (= Double/MIN_VALUE 4.9E-324) (pos? Double/MIN_VALUE) (= 0.0 (/ Double/MIN_VALUE 2)))
(show (< 0 Double/MIN_VALUE 1.0E-300) (> Double/MAX_VALUE 1.0E308))
(show (map #(Double/isNaN %) [1.0 ##NaN 2.0]))
(show (filter #(Double/isInfinite %) [1.0 ##Inf ##-Inf 2.0]))
(show (try (Double/isNaN nil) (catch NullPointerException _ :npe)))
