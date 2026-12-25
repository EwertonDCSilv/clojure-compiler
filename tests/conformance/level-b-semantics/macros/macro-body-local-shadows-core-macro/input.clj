;; Inside a macro body that the bootstrap interpreter runs, a local shadows a
;; core macro, as on the JVM (#1151).
(defmacro m [] (let [when (fn [a b] [:local a b])] `(quote ~(when 1 2))))
(prn (m))
