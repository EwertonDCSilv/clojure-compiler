(defn try-div [x y]
  (try (/ x y) (catch ArithmeticException e (ex-message e))))
(prn (try-div 1.0 0) (try-div 1 0.0) (try-div 1.0 -0.0))
(prn (try-div ##NaN 0.0) (try-div 1.0 ##NaN) (try-div 3.0 2.0))
