(ns records-protocols.deftype-star)

(defprotocol Shape
  (area [s])
  (describe [s label]))

;; The form the JVM deftype macro emits; deftype* itself defines no ->Square.
(deftype* records-protocols.deftype-star/Square records_protocols.deftype_star.Square [side]
  :implements [records_protocols.deftype_star.Shape clojure.lang.IType]
  (area [_] (* side side))
  (describe [this label] [label (area this)]))

(def sq (records_protocols.deftype_star.Square. 4))
(prn (area sq) (describe sq :sq))
(prn (= sq sq) (= sq (records_protocols.deftype_star.Square. 4)) (map? sq))
