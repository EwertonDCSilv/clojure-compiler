(ns official-reader.numbers-long-range)

(doseq [x [9223372036854775807 -9223372036854775808]]
  (println x (instance? Long x)))
