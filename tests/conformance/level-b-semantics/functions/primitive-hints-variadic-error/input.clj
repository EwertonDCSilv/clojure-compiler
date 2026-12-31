(ns b.functions.primitive-hints-variadic-error)

(defn rest-args [^long a & more] a)

(prn (rest-args 1 2))
