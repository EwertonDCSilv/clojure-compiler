(ns b.functions.primitive-hints-arity-error)

(defn five [^double a b c d e] a)

(prn (five 1 2 3 4 5))
