(ns app.macros)

(defmacro twice [x] `(* 2 ~x))

(defmacro twice-twice [x] `(twice (twice ~x)))
