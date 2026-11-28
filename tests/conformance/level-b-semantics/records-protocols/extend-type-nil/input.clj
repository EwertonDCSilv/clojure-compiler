(defprotocol P (value [x]))
(extend-type nil P (value [x] :nil-value))
(println (value nil))
