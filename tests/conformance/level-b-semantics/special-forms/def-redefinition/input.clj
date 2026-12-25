(ns app.main)

;; A later top-level def or defn of a name replaces its root: calls made
;; afterwards, from functions defined before, see the new value (#1275).
(defn f [] 1)
(def x :a)
(defn g [] [(f) x])
(println (g))

(defn f [] 2)
(def x :b)
(println (g) (f) x)

(defn- f "docstring" ([] 3) ([y] y))
(println (f) (f 4) (g))

(defn countdown [n] (if (pos? n) (countdown (dec n)) :done))
(defn countdown [n] (if (pos? n) (countdown (- n 2)) [:done n]))
(println (countdown 5) (f 7))
