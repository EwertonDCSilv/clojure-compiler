;; A local shadows a user macro in operator position, as on the JVM (#1152).
(defmacro twice [x] `(do ~x ~x))
(prn (let [twice (fn [x] [:local x])] (twice 1))
     ((fn [twice] (twice 2)) (fn [x] [:param x])))
