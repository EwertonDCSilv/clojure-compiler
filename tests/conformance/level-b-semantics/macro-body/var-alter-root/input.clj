(def z 1)
(alter-var-root (var z) inc)
(prn z)
