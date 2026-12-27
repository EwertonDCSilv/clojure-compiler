(ns libspec.ops)

(defmacro twice
  "Evaluates x twice as an argument to addition."
  [x]
  (list '+ x x))

(defmacro thrice
  "Evaluates x three times as an argument to addition."
  [x]
  (list '+ x x x))
