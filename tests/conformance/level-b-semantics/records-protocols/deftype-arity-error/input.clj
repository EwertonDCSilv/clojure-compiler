(ns records-protocols.deftype-arity-error)

(deftype Pair [a b])

(prn (Pair. 1))
