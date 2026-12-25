(ns lib.flows)

(defmacro twice [x]
  (list 'do x x))

(defmacro unless [test & body]
  `(if ~test nil (do ~@body)))
