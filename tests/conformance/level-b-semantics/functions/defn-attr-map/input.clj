(ns b.defn-attr-map)

(defn with-doc-and-attrs
  "Adds one."
  {:added "1.0"}
  [x]
  (inc x))

(defn with-attrs {:added "1.0" :dynamic false} [x] (dec x))

(defn- private-with-attrs
  "Doubles."
  {:private true}
  [x]
  (* 2 x))

(defn multi
  "Multi-arity with a trailing attribute map."
  ([x] (multi x 10))
  ([x y] (+ x y))
  {:added "2.0"})

(defn -main []
  (println (with-doc-and-attrs 1) (with-attrs 1) (private-with-attrs 4))
  (println (multi 1) (multi 1 2) (map with-attrs [5 6])))
(-main)
