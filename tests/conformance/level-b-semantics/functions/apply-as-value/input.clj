(ns functions.apply-as-value)

;; apply passed as a value, as rewrite-clj's node/generators does (#956).

(defn- f [x] (inc x))

(defn call-all
  "Applies each function to its argument vector."
  [fs argss]
  (map apply fs argss))

(println (call-all [+ - str] [[1 2] [5 3] [:a "b" nil]]))
(println (apply apply [+ 1 [2 3]]) ((comp (partial apply max) reverse) [3 9 4]))
(let [ap apply]
  (println (ap vector 1 2 [3]) (ap f [1]) (ap #'f [2]) (ap + 1 2 3 [4 5]) (ap list nil)))
(println (reduce (fn [acc g] (apply g acc)) [1 2] [vector list]) (#'f 1) (apply #'f [3]))
