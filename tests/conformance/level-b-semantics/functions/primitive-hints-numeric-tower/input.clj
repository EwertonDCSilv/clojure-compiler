(ns b.functions.primitive-hints-numeric-tower)

(defn as-double "Returns its ^double argument." [^double x] x)
(defn as-long "Returns its ^long argument." [^long x] x)
(defn ^double named-double "Returns x under a ^double name tag." [x] x)

(defn -main []
  (prn (as-double 1/2) (as-double 1.5M) (as-double -3/4) (named-double 1/4))
  (prn (as-long 7/2) (as-long -7/2) (as-long 1.5M) (as-long -2.5M)))
(-main)
