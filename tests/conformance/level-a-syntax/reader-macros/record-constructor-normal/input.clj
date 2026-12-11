(ns reader-macros.record-ctor)

(defrecord Point [x y])

(def positional #reader_macros.record_ctor.Point[1 2])
(def keyed #reader_macros.record_ctor.Point{:x 3 :y 4})

(println (:x positional) (:y positional) (= positional (->Point 1 2)))
(println (:x keyed) (:y keyed) (= keyed (map->Point {:x 3 :y 4})))
(println (record? positional) (instance? Point keyed))
