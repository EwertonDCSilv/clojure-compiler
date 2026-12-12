(ns official-reader.numbers-double)

(doseq [x [+1.0e+1 +1.e+1 +1e+1 +1.0e1 +1.e1 +1e1 +1.0e-1 +1.e-1 +1e-1
           1.0e+1 1.e+1 1e+1 1.0e1 1.e1 1e1 1.0e-1 1.e-1 1e-1
           -1.0e+1 -1.e+1 -1e+1 -1.0e1 -1.e1 -1e1 -1.0e-1 -1.e-1 -1e-1
           +1.0 +1. 1.0 1. +0.0 +0. 0.0 0. -0.0 -0. -1.0 -1.]]
  (println x (instance? Double x)))
