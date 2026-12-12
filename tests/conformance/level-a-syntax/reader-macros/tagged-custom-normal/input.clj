(ns app.main
  (:require [app.readers]))

(prn #app/id [1 2 3])
(prn '#app/id [4 5])
(prn `(f #app/id [6]))
(prn {:k #app/id [7 8]} #{#app/id [9]})
(prn #app/pair (+ 1 2))
(prn (let [x 10] #app/pair x))
(defn id-of [] #app/id [:a :b])
(prn (id-of))
