(ns reader-macros.record-boundary)

(defrecord Point [x y])
(defrecord Unit [])

;; The body is data: nothing inside the literal is evaluated.
(let [p #reader_macros.record_boundary.Point[(inc 1) sym]]
  (println (:x p) (:y p) (seq? (:x p)) (symbol? (:y p))))

;; A map body leaves missing fields nil and keeps extra keys.
(let [q #reader_macros.record_boundary.Point{:x 1 :z [a b]}]
  (println (:y q) (:z q) (count q) (contains? q :y)))

;; Trivia may separate the class from `#` and from the body.
(println (:y # reader_macros.record_boundary.Point ,[5 6]))
(println (= #reader_macros.record_boundary.Unit[] (->Unit))
         (= #reader_macros.record_boundary.Unit{} (->Unit)))
(println (mapv :x [#reader_macros.record_boundary.Point[7 8]
                   #reader_macros.record_boundary.Point{:x 9}]))
