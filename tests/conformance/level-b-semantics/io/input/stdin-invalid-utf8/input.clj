(ns b.io.invalid-utf8)
(defn -main []
  (println
    (try
      (do (read-line) :unexpected)
      (catch Throwable error (get error :kind)))))
(-main)
