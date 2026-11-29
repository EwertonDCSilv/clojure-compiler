(ns b.destructuring.associative-error)
(defn -main [] (let [{:foo [a]} {:foo 1}] a))
(-main)
