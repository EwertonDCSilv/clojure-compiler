(println (mapv parse-long ["+42" "01" "-9223372036854775808" "9223372036854775808" " 1" "-"]))
(println (mapv parse-double [" 1.5 " "-0.0" "1e2" "bad" "NaN" "+Infinity"]))
(println (mapv parse-boolean ["true" "false" "TRUE" " false" ""]))
(doseq [parse [parse-long parse-double parse-boolean]]
  (println (try (parse nil) (catch IllegalArgumentException e (ex-message e))))
  (println (try (parse 1) (catch IllegalArgumentException e (ex-message e)))))
