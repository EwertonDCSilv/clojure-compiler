(ns c.assert)
(defn -main []
  (println (assert true) (assert (= 1 1) "ok"))
  (println (try (assert (= 1 2)) (catch Throwable e (ex-message e))))
  (println (try (assert nil "must be set") (catch Throwable e (ex-message e))))
  (println (try (assert (pos? -1) (str "got " -1)) (catch Throwable e (ex-message e)))))
(-main)
