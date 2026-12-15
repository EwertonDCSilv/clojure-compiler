;; with-local-vars binds anonymous Vars; var-get and var-set read and replace them.
(prn (with-local-vars [x 1 y 2]
       (var-set x (+ (var-get x) (var-get y)))
       [(var-get x) @y (var? x)]))
;; A local Var escapes the form and keeps working, as tools.reader's make-var does.
(defn make-var [] (with-local-vars [v nil] v))
(def cell (make-var))
(prn (var? cell) (bound? cell))
;; alter-var-root applies a function to the root and returns the new value.
(prn (alter-var-root cell (constantly {:offset 0})) @cell)
(prn (alter-var-root cell update :offset + 5) @cell)
;; alter-var-root on a global Var changes it for every reader.
(def counter 10)
(defn read-counter [] counter)
(prn (alter-var-root #'counter inc) counter (read-counter))
(prn (alter-var-root #'counter * 3) (read-counter))
;; The values survive allocation.
(alter-var-root cell assoc :big (vec (range 100)))
(dotimes [_ 200] (vec (range 50)))
(prn (count (:big @cell)) (:offset @cell))
