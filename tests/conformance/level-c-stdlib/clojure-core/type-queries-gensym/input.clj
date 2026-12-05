(ns c.type-queries-gensym)

(defprotocol Greeter
  (greet [this]))

(defrecord Person [name])

(extend-type Person
  Greeter
  (greet [p] (str "hi " (:name p))))

(extend-protocol Greeter
  String
  (greet [s] (str "hello " s)))

(defn -main []
  (println (fn? inc) (fn? (fn [x] x)) (fn? :k) (fn? {}) (fn? nil) (count (filter fn? [1 inc "a"])))
  (println (sorted? (sorted-map :a 1)) (sorted? (sorted-set 1)) (sorted? {:a 1}) (sorted? [1]) (sorted? nil))
  (println (satisfies? Greeter (->Person "a")) (satisfies? Greeter "s") (satisfies? Greeter 1) (satisfies? Greeter nil))
  (let [a (gensym) b (gensym "item-")]
    (println (symbol? a) (not= a b) (= "item-" (subs (name b) 0 5)) (= "G__" (subs (name a) 0 3)))))
(-main)
