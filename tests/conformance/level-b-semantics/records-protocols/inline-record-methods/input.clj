(ns b.records-inline-record-methods)

(defprotocol Greeter
  (greet [this])
  (greet-with [this prefix]))

(defprotocol Area
  (area [shape]))

(defrecord Person [name]
  Greeter
  (greet [_] (str "hi " name))
  (greet-with [this prefix] (str prefix " " (:name this))))

(defrecord Rect [w h]
  Area
  (area [_] (* w h))
  Greeter
  (greet [r] (str "rect " w "x" h " " (area r)))
  (greet-with [_ prefix] prefix))

(defn -main []
  (println (greet (->Person "ana")) (greet-with (->Person "bo") "hello"))
  (println (area (->Rect 2 3)) (greet (->Rect 1 4)) (greet-with (->Rect 1 1) "p"))
  (println (satisfies? Greeter (->Person "z")) (satisfies? Area (->Person "z")) (map area [(->Rect 1 2) (->Rect 3 3)])))
(-main)
