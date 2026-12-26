(let [captured 1]
  (defn helper [x] (+ captured x)))
(defmacro result [] (helper 41))
(println (result) (helper 1))
