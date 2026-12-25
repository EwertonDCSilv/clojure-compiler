(defn sum3 [[x y] {:keys [z]}] (+ x y z))
(prn (sum3 [1 2] {:z 3}))
