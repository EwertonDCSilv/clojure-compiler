;; reify of program protocols and interfaces: methods close over the
;; enclosing locals, a method may have several arities, and `this` is the
;; reified object.
(defprotocol Shape
  (area [this])
  (scale [this k] [this kx ky]))

(defprotocol Named
  (label [this]))

(definterface Sized
  (corners []))

(defprotocol Unused
  (never [this]))

(defn rect [w h]
  (reify
    Shape
    (area [_] (* w h))
    (scale [_ k] (rect (* w k) (* h k)))
    (scale [_ kx ky] (rect (* w kx) (* h ky)))
    Named
    (label [this] (str "rect " w "x" h " area " (area this)))
    Sized
    (corners [_] 4)))

(defn counter [start]
  (let [n (atom start)]
    (reify Named
      (label [_] (str "count " (swap! n inc))))))

(let [r (rect 2 3)
      c (counter 10)]
  (println (area r))
  (println (area (scale r 2)))
  (println (area (scale r 2 5)))
  (println (label r) (.corners r))
  (println (label c) (label c))
  (println (satisfies? Shape r) (satisfies? Named r) (satisfies? Unused r))
  (println (satisfies? Shape c) (satisfies? Named c))
  (println (map area [(rect 1 1) (rect 4 5)]))
  (println (= (class (rect 1 1)) (class (rect 2 2))) (identical? r r))
  (println (try (never r) (catch IllegalArgumentException _ :no-impl))))
