(ns b.computed-extend-target)

;; A type computed by a call is extended when the extension runs (#1355).
(defprotocol Schema (spec [this]) (explain [this]))
(defmacro extend-primitive [cast-sym class-sym]
  (let [qualified-cast-sym `(class @(resolve '~cast-sym))]
    `(extend-protocol Schema
       ~qualified-cast-sym
       (spec [this#] [:cast '~cast-sym])
       (explain [this#] '~cast-sym))))
(extend-primitive frequencies Double)
(println (satisfies? Schema inc) (satisfies? Schema {}))
(extend-type (class 1) Schema (spec [x] [:long x]) (explain [_] 'long))
(println (spec 5) (explain 7) (satisfies? Schema 1))
(extend (class "s") Schema {:spec (fn [x] [:str x]) :explain (fn [_] 'str)})
(println (spec "q"))
(extend-protocol Schema (class {}) (spec [m] [:map (count m)]) (explain [{:keys [a]}] a))
(println (spec {:a 1}) (explain {:a 2}))
(defn install! [x tag] (extend (class x) Schema {:spec (fn [x] [tag x])}))
(install! :k :kw)
(println (spec :z))
(defmacro extend-array [cast-sym array-class]
  `(extend-protocol Schema ~array-class (spec [this#] [:array '~cast-sym]) (explain [_#] '~cast-sym)))
(extend-array longs (Class/forName "[J"))
(println (spec (long-array 2)) (explain (long-array 0)))
