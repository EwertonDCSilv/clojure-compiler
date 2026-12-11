;; format's %f and %e round half up over the double's shortest decimal digits,
;; as java.util.Formatter does, and pad with zeros past them.
(println (format "%.2f %.2f %.2f" 0.125 2.675 -1.005))
(println (format "%f|%.0f|%.0f|%.0f|%10.3f|" 1.5 2.5 0.5 -0.5 3.14159))
(println (format "%.1f %.1f %.1f %.1f %.1f" 0.05 0.15 0.25 0.35 0.04))
(println (format "%e %e %.2e %.0e %.1e %e" 1.5 123456.789 0.000123456 9.5 9.96 0.0))
(println (format "%.20f %.15f %.3f %.3f" (+ 0.1 0.2) 0.1 1e-10 1e20))
(println (format "%f %f %.1f %.2f %e" 0.0 -0.0 -0.04 999.995 1e-300))
(println (format "[%-10.2f] [%010.2f] [%8.3e]" 1.0 -1.5 12.5))
(println (format "%f %f %e" ##NaN ##Inf ##-Inf))
(println (count (format "%f" 1e300)) (subs (format "%f" 1e300) 0 12))
(println (format "%s=%.2f" "total" 10.0))
(defn failed [f] (try (f) (catch Exception _ :error)))
(println (failed #(format "%.2f" 1)) (failed #(format "%.2d" 1)) (failed #(format "%f" "x")))
