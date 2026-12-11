(ns reader-macros.record-arity)
(defrecord Point [x y])
(def p #reader_macros.record_arity.Point[1 2 3])
