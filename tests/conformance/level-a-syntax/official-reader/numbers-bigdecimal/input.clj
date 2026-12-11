(ns official-reader.numbers-bigdecimal)

(doseq [x [9223372036854775808M -9223372036854775809M 2147483647M +1M 1M +0M 0M -0M -1M
           -2147483648M +1.0e+1M +1.e+1M +1e+1M +1.0e1M +1.e1M +1e1M +1.0e-1M +1.e-1M
           +1e-1M 1.0e+1M 1.e+1M 1e+1M 1.0e1M 1.e1M 1e1M 1.0e-1M 1.e-1M 1e-1M -1.0e+1M
           -1.e+1M -1e+1M -1.0e1M -1.e1M -1e1M -1.0e-1M -1.e-1M -1e-1M +1.0M +1.M 1.0M
           1.M +0.0M +0.M 0.0M 0.M -0.0M -0.M -1.0M -1.M]]
  (println (instance? BigDecimal x)))
