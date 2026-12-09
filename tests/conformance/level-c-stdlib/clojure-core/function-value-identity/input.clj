(defn add [a x] (+ a x))
(defn make [] (fn [] 1))

;; A function reference keeps one identity, as a var's function on the JVM.
(println (identical? add add) (= add add))
(let [f add g add] (println (identical? f g)))
;; Each evaluation of a fn literal is a new object.
(println (identical? (make) (make)))

;; Capture-free literals passed to callback-only core functions.
(println (reduce (fn [a x] (+ a x)) 0 [1 2 3]))
(println (reduce (fn [a x] (+ a x)) [1 2 3]))
(println (mapv (fn [v] (reduce (fn [a x] (+ a x)) 0 v)) [[1 2] [3 4] []]))
(println (filterv (fn [x] (odd? x)) [1 2 3 4 5]))
(println (some (fn [x] (when (> x 2) (* x 10))) [1 2 3 4]))
(println (every? (fn [x] (pos? x)) [1 2 3]) (every? (fn [x] (pos? x)) [1 -2]))
(println (reduce-kv (fn [acc k v] (+ acc k v)) 0 [10 20 30]))
(println (reduce add 0 [4 5 6]))
;; A literal with captures, and one passed to map, are unchanged.
(println (mapv (fn [i] (reduce (fn [a x] (+ a x i)) 0 [1 2])) [0 1 2]))
(println (vec (map (fn [x] (* x 2)) [1 2 3])))
;; The same literal site reused across iterations.
(println (loop [i 0 acc []]
           (if (< i 3)
             (recur (inc i) (conj acc (reduce (fn [a x] (+ a x)) i [1 2])))
             acc)))
