(ns set-compiler-flags)

;; The compiler flags accept set! anywhere and return the new value; native code
;; generation ignores them.
(set! *warn-on-reflection* true)
(set! *unchecked-math* :warn-on-boxed)
(prn (set! *warn-on-reflection* false))
(prn (set! *unchecked-math* true))
(prn (when (pos? 1) (set! *unchecked-math* :warn-on-boxed)))
(prn (let [flag false] (set! *warn-on-reflection* flag)))
(set! *unchecked-math* false)

(defn add-one [x]
  (set! *unchecked-math* false)
  (+ x 1))
(prn (add-one 41))
