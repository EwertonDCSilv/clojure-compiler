(defprotocol Render (render [x]))
(extend Character Render {:render (fn [x] [:direct x])})
(println (render \a))
(extend-type java.lang.Character Render
  (render [x] [:inline x]))
(println (render \z))
(println (satisfies? Render 97))
(extend-protocol Render
  Character (render [x] [:protocol x])
  Boolean (render [_] :boolean)
  String (render [_] :string)
  clojure.lang.Keyword (render [_] :keyword))
(println (satisfies? Render \a))
(println (mapv render [\a true "a" :a]))
