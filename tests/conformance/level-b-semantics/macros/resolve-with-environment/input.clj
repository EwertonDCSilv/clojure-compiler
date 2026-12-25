;; resolve with an environment: a symbol that is a local of &env resolves to
;; nil, as schema's macros ask (resolve env sym) (#1264).
(defmacro kind [s]
  (cond (resolve &env s) :var
        (contains? &env s) :local
        :else :unknown))

(defmacro resolved [s]
  (str (resolve {} s)))

(println (kind inc) (kind no-such-name) (let [inc 1] (kind inc)))
(println (resolved inc) (resolved map) (resolved no-such-name))
(println ((fn [map] (kind map)) 0) (kind map))
