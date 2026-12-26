;; Gabriel's DERIV: symbolic derivative of a polynomial, as nested lists.
(declare deriv)
(defn deriv-aux [e] (list '/ (deriv e) e))
(defn deriv [e]
  (cond
    (not (seq? e)) (if (= e 'x) 1 0)
    (= (first e) '+) (cons '+ (map deriv (rest e)))
    (= (first e) '-) (cons '- (map deriv (rest e)))
    (= (first e) '*) (list '* e (cons '+ (map deriv-aux (rest e))))
    (= (first e) '/) (list '- (list '/ (deriv (second e)) (nth e 2))
                           (list '/ (second e) (list '* (nth e 2) (nth e 2) (deriv (nth e 2)))))
    :else 'error))
(defn size [t] (if (seq? t) (reduce + 1 (map size t)) 1))
(def poly '(+ (* 3 x x) (* a x x) (* b x) 5))
(println (loop [i 0 acc 0] (if (< i 200000) (recur (inc i) (+ acc (size (deriv poly)))) acc)))
