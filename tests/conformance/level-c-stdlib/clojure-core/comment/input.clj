(ns c.comment)

(comment
  (undefined-function 1 2)
  (def never-defined 3))

(defn -main []
  (println (comment anything at all) (comment))
  (println (do (comment (/ 1 0)) :after)))
(-main)
