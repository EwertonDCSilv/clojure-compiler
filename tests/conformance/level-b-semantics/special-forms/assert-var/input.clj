(ns app.main)

(println *assert*)
(println (binding [*assert* false] *assert*))
(println (if *assert* :checking :elided))
(println (try (assert (= 1 2) "never") (catch Throwable e (ex-message e))))
