;; print, println, pr and prn evaluate every argument before printing, so a
;; later argument's output comes before the whole line, as on the JVM (#1086).
(prn 1 (do (println "x") 2))
(println :a (do (print "y") :b))
(pr :p (do (prn :inner) :q))
(newline)
(print "s" (do (pr [1 "t"]) 3) (do (print "!") 4))
(newline)
(prn (with-out-str (println 1 (do (print "z") 2))))
(let [log (atom [])]
  (prn (do (swap! log conj :a) :a) (do (swap! log conj :b) @log)))
