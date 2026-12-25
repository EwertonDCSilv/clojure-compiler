(ns app.main
  (:import com.rpl.specter.MutableCell))

(defmacro counted [& forms]
  (let [cell (MutableCell. 0)]
    (doseq [_ forms]
      (.set cell (inc (.get cell))))
    `[~(.get cell) ~@forms]))

(def cell (MutableCell. :start))

(println (.get cell))
(println (.set cell [1 2]) (.get cell))
(println (counted :a :b :c))
(println (instance? MutableCell cell) (class cell))
(let [shared (com.rpl.specter.MutableCell. 1)]
  (dotimes [i 3] (.set shared (* 2 (.get shared))))
  (println (.get shared)))
