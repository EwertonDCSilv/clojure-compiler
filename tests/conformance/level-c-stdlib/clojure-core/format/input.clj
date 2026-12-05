(ns c.format)
(defn -main []
  (println (format "%s should have been %s but was %s" :a [1 2] nil))
  (println (format " %s (repeats %,d times)" "x" 1234567) (format "%,d|%,d|%,d" 12 -1234 1000))
  (println (format "%d%% done%n" 50) (format "no directives") (format "%s %s" 1 "two"))
  (println (try (format "%q" 1) (catch Exception _ :unsupported)))
  (println (binding [*print-length* 3] *print-length*) *print-length* *print-level*))
(-main)
