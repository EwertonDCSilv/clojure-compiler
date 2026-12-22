(ns user)

(defmulti shape "Describes a shape map." :kind)
(defmethod shape :circle [m] (str "circle " (:r m)))
(defmethod shape :default [m] (str "other " (:kind m)))

(defmulti pair (fn [a b] [a b]))
(defmethod pair [:x 1] [_ _] :x1)

(defmulti fallback identity :default ::none)
(defmethod fallback ::none [v] [:none v])

(defn- describe [m] (shape m))

(defmacro shapes []
  [(shape {:kind :circle :r 2}) (describe {:kind :square}) (pair :x 1) (fallback 5)])

(defmacro missing []
  (try
    (pair :y 2)
    (catch IllegalArgumentException e (ex-message e))))

(defmacro introspect []
  (let [before (count (methods shape))]
    (remove-method shape :circle)
    [before
     (count (methods shape))
     (some? (get-method shape :circle))
     (nil? (get-method pair [:q 0]))
     (shape {:kind :circle})]))

(prn (shapes))
(prn (missing))
(prn (introspect))
