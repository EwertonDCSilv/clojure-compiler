(ns records-protocols.deftype-star-boundary)

;; A type with fields and no methods, implementing only the marker interface.
(deftype* records-protocols.deftype-star-boundary/Pair records_protocols.deftype_star_boundary.Pair [a b]
  :implements [clojure.lang.IType])

(defprotocol Sum (total [p]))
(extend-type records_protocols.deftype_star_boundary.Pair
  Sum
  (total [p] :extended))

(def p (records_protocols.deftype_star_boundary.Pair. 1 2))
(prn (total p) (satisfies? Sum p) (identical? p p))
