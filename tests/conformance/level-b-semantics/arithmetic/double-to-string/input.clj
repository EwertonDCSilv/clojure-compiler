;; Doubles print with JDK 21's Double.toString text (#619): the shortest
;; round-trip digits, at least two, the nearest decimal on a tie to even,
;; plain notation in [1e-3, 1e7) and d.dddE±n outside it, in print, str, pr
;; and inside collections; str of NaN and the infinities names them in words.
(println 1234567.0 9007199254740993.0 1e10 4.9e-324 1e-4 0.001 9999999.0 1e7)
(prn (str 1e7) [1e10 1e-4] (/ 1.0 3) 1e308 -0.0 ##Inf ##-Inf ##NaN)
(prn Double/MAX_VALUE Double/MIN_VALUE 2.2250738585072014E-308 0.1 100.0 1.5e300 123456.789)
(prn (pr-str 5e-324) (* 0.1 3) 2e22 1e21 1e23)
(prn ##Inf ##-Inf ##NaN [##Inf] (pr-str ##-Inf))
(println ##Inf ##-Inf ##NaN [##Inf -0.0])
(prn (str ##Inf) (str ##-Inf) (str ##NaN) (str [##NaN 1e7]))
(prn 7.120236347223045E-307 8.209073602596753E-289 (Math/scalb 1.0 (int -1017)))
(prn (+ 77756001592840.0 0.125) 5.0E-324 -1234567.0 1.0E-3 9.999999999999999E-4)
