(ns records-protocols.deftype-boundary)

(defprotocol Shape
  (area [s])
  (scale [s k]))

(defprotocol Echo
  (echo [x w]))

(deftype Rect [w h]
  Shape
  (area [_] (* w h))
  (scale [this k] (if (= k 1) this (Rect. (* w k) (* h k))))
  Echo
  ;; A method parameter shadows the field of the same name.
  (echo [_ w] [w h]))

(deftype Empty [])

(def r (->Rect 2 3))
(prn (area r) (area (scale r 2)) (echo r :param))
;; Instances compare by identity and are not maps.
(prn (= r r) (= r (->Rect 2 3)) (identical? r (scale r 1)))
(prn (map? r) (get r :w) (:w r))
(prn (= (type r) Rect) (= (type (Empty.)) Rect))
