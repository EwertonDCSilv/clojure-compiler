(ns lib.macros)

(defmacro twice [x] `(do ~x ~x))

(defmacro unless [test & body] `(if ~test nil (do ~@body)))
