(ns b.records-protocols-extend-map)

;; The extend function with a literal map of functions, protocol interfaces as
;; instance? classes and a protocol's :impls, as tools.reader's reader_types
;; uses them (#905).

(defprotocol Shape
  (area [s])
  (describe [s] [s prefix]))

(defprotocol Named
  (label [x]))

(defrecord Square [side]
  Shape
  (area [_] (* side side))
  (describe [s] (describe s ">"))
  (describe [_ prefix] (str prefix " square")))

(deftype Circle [r]
  Shape
  (area [_] (* 3 r r))
  (describe [_] "circle")
  (describe [_ prefix] (str prefix " circle")))

(defrecord Point [x y])

(def point-area (constantly 0))

(extend Point
  Shape
  {:area point-area
   :describe (fn ([_] "point") ([_ prefix] (str prefix " point")))}
  Named
  {:label (fn [p] (str "P" (:x p) (:y p)))})

(extend String
  Named
  {:label (fn [s] (str "S:" s))})

(prn (area (->Point 1 2)) (describe (->Point 1 2)) (describe (->Point 1 2) "*")
     (label (->Point 1 2)) (label "x"))
(prn (area (->Square 3)) (describe (->Square 3)) (area (->Circle 2)) (describe (->Circle 2) "-"))
(prn (instance? b.records_protocols_extend_map.Shape (->Square 3))
     (instance? b.records_protocols_extend_map.Shape (->Circle 1))
     (instance? b.records_protocols_extend_map.Shape (->Point 1 2))
     (instance? b.records_protocols_extend_map.Named "x")
     (instance? b.records_protocols_extend_map.Shape nil))
(prn (satisfies? Shape (->Point 1 2)) (satisfies? Named "x") (satisfies? Named 1))
(prn (contains? (:impls Shape) Point) (contains? (:impls Shape) Square)
     (contains? (:impls Named) String) (some? (get (:impls Named) Long)))
(prn (sort (keys (get (:impls Shape) Point))) ((:label (get (:impls Named) String)) "y")
     ((:area (get (:impls Shape) Point)) (->Point 5 5)))
