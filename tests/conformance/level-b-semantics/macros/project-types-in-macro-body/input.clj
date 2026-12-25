;; deftype and defrecord of the project in a macro body: constructors,
;; fields and inline protocol methods (#1267).
(ns app.shapes)

(defprotocol Area
  (area [shape])
  (scaled [shape k]))

(deftype Rect [w h]
  Area
  (area [_] (* w h))
  (scaled [_ k] (* k w h)))

(defrecord Circle [r]
  Area
  (area [_] (* 3 r r))
  (scaled [_ k] (* k 3 r r)))

(defrecord Cached [dynamic? precompiled])

(defmacro measure []
  (let [rect (Rect. 2 3)
        circle (->Circle 2)
        cached (map->Cached {:precompiled :p})]
    (list 'quote
          [(.-w rect) (.h rect) (area rect) (scaled rect 10)
           (:r circle) (.-r circle) (area circle) (scaled circle 2)
           (instance? Rect rect) (instance? Circle circle) (record? circle)
           (record? rect) (= Circle (type circle)) (map? circle)
           (.-precompiled cached) (:dynamic? cached)
           (= (->Circle 2) circle) (= {:r 2} circle)
           (pr-str (assoc circle :tag 1)) (pr-str (dissoc circle :r))])))

(println (measure))
(println [(area (->Rect 2 3)) (area (->Circle 2)) (:r (->Circle 5))])
