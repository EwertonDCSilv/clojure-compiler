(ns records-protocols.deftype-star-error)

(deftype* records-protocols.deftype-star-error/T records_protocols.deftype_star_error.T [x]
  :implements [clojure.lang.IType]
  (foo [_] x))
