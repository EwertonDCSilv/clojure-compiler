;; reify of the clojure.lang read and function interfaces and of Object: the
;; core functions call the object's methods.
(defn box [items]
  (reify
    clojure.lang.Counted
    (count [_] (count items))
    clojure.lang.ILookup
    (valAt [_ k] (get items k))
    (valAt [_ k not-found] (get items k not-found))
    clojure.lang.Indexed
    (nth [_ i] (nth items i))
    (nth [_ i not-found] (nth items i not-found))
    clojure.lang.Seqable
    (seq [_] (seq items))
    clojure.lang.IDeref
    (deref [_] (first items))
    Object
    (toString [_] (str "box" items))))

(def adder
  (reify clojure.lang.IFn
    (invoke [_] 0)
    (invoke [_ a] a)
    (invoke [_ a b] (+ a b))
    (invoke [_ a b c] (+ a b c))
    (applyTo [_ args] (apply + args))))

(defn point [x y]
  (reify
    clojure.lang.IHashEq
    (hasheq [_] (+ (* 31 x) y))
    Object
    (equals [this other] (and (instance? clojure.lang.IHashEq other) (= (hash this) (hash other))))
    (hashCode [_] 7)
    (toString [_] (str "<" x "," y ">"))))

(let [b (box [:a :b :c])]
  (println (count b) (get b 1) (get b 9 :none) (nth b 2) (nth b 7 :out))
  (println (seq b) (map name b) @b (str b) (str "[" b "]")))

(println (adder) (adder 1) (adder 1 2) (adder 1 2 3) (apply adder [1 2 3]) (map adder [5 6]))

(let [p (point 1 2) q (point 1 2) r (point 2 1)]
  (println (hash p) (= p q) (= p r) (str p) (hash (reify Object (hashCode [_] 7)))))

(let [m (with-meta (box [1]) {:tag :x})]
  (println (meta m) (count m) (str m)))
